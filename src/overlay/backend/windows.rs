use crate::diagnostics;
use crate::overlay::{self, OverlayAction, OverlayWidget, RegisteredTab};
use egui::{Context, ProgressBar};
use egui_d3d9::EguiDx9;
use minhook::MinHook;
use std::cell::RefCell;
use std::ffi::c_void;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;
use windows_059::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_059::Win32::Graphics::Direct3D9::{
    D3DDEVICE_CREATION_PARAMETERS, D3DPRESENT_PARAMETERS, IDirect3DDevice9,
};
use windows_059::Win32::Graphics::Gdi::RGNDATA;
use windows_059::Win32::UI::WindowsAndMessaging::{
    CallWindowProcW, GWLP_WNDPROC, SetWindowLongPtrW, WM_KEYUP, WNDPROC,
};
use windows_059::core::HRESULT;

const VK_F10: usize = 0x79;

type PresentFn = unsafe extern "system" fn(
    IDirect3DDevice9,
    *const RECT,
    *const RECT,
    HWND,
    *const RGNDATA,
) -> HRESULT;
type ResetFn = unsafe extern "system" fn(IDirect3DDevice9, *const D3DPRESENT_PARAMETERS) -> HRESULT;

static STARTED: AtomicBool = AtomicBool::new(false);
static VISIBLE: AtomicBool = AtomicBool::new(false);
static OLD_WND_PROC: AtomicUsize = AtomicUsize::new(0);
static ORIGINAL_PRESENT: AtomicUsize = AtomicUsize::new(0);
static ORIGINAL_RESET: AtomicUsize = AtomicUsize::new(0);
static RENDER_FAILED: AtomicBool = AtomicBool::new(false);

thread_local! {
    static APP: RefCell<Option<EguiDx9<OverlayUiState>>> = const { RefCell::new(None) };
}

#[derive(Default)]
struct OverlayUiState {
    selected: usize,
}

pub(super) fn start() {
    if STARTED.swap(true, Ordering::SeqCst) {
        return;
    }
    let spawn = std::thread::Builder::new()
        .name("ltsdk2-overlay".to_string())
        .spawn(install_hooks);
    if let Err(error) = spawn {
        STARTED.store(false, Ordering::SeqCst);
        diagnostics::error("overlay", format!("D3D9 hook thread spawn failed: {error}"));
    }
}

fn install_hooks() {
    // The SDK can initialize before the game has created/loaded Direct3D9.
    let methods = loop {
        match shroud::directx9::methods() {
            Ok(methods) => break methods,
            Err(error) => {
                diagnostics::warn("overlay", format!("waiting for D3D9 methods: {error}"));
                std::thread::sleep(Duration::from_secs(1));
            }
        }
    };
    let reset_target = methods.device_vmt()[16] as *mut c_void;
    let present_target = methods.device_vmt()[17] as *mut c_void;
    let installed = unsafe { install_minhook(present_target, reset_target) };
    match installed {
        Ok(()) => diagnostics::info(
            "overlay",
            "D3D9 Present/Reset hooks installed (F10 toggles UI)",
        ),
        Err(error) => {
            STARTED.store(false, Ordering::SeqCst);
            diagnostics::error("overlay", format!("D3D9 hook installation failed: {error}"));
        }
    }
}

unsafe fn install_minhook(
    present_target: *mut c_void,
    reset_target: *mut c_void,
) -> Result<(), minhook::MH_STATUS> {
    let original_present =
        unsafe { MinHook::create_hook(present_target, present_detour as *mut c_void)? };
    ORIGINAL_PRESENT.store(original_present as usize, Ordering::SeqCst);
    let original_reset =
        unsafe { MinHook::create_hook(reset_target, reset_detour as *mut c_void)? };
    ORIGINAL_RESET.store(original_reset as usize, Ordering::SeqCst);
    unsafe {
        MinHook::queue_enable_hook(present_target)?;
        MinHook::queue_enable_hook(reset_target)?;
        MinHook::apply_queued()
    }
}

unsafe extern "system" fn present_detour(
    device: IDirect3DDevice9,
    source_rect: *const RECT,
    dest_rect: *const RECT,
    window: HWND,
    dirty_region: *const RGNDATA,
) -> HRESULT {
    if !RENDER_FAILED.load(Ordering::Relaxed) {
        let rendered = catch_unwind(AssertUnwindSafe(|| {
            APP.with_borrow_mut(|app| {
                if app.is_none() {
                    initialize_app(app, &device);
                }
                if VISIBLE.load(Ordering::Relaxed)
                    && let Some(app) = app.as_mut()
                {
                    app.present(&device);
                }
            });
        }));
        if rendered.is_err() {
            RENDER_FAILED.store(true, Ordering::SeqCst);
            diagnostics::error(
                "overlay",
                "eGUI renderer panicked; overlay disabled for this session",
            );
        }
    }
    let original: PresentFn =
        unsafe { std::mem::transmute(ORIGINAL_PRESENT.load(Ordering::SeqCst)) };
    unsafe { original(device, source_rect, dest_rect, window, dirty_region) }
}

fn initialize_app(app: &mut Option<EguiDx9<OverlayUiState>>, device: &IDirect3DDevice9) {
    let mut parameters = D3DDEVICE_CREATION_PARAMETERS::default();
    if unsafe { device.GetCreationParameters(&mut parameters) }.is_err()
        || parameters.hFocusWindow.is_invalid()
    {
        diagnostics::warn("overlay", "D3D9 device has no usable focus window");
        return;
    }
    let hwnd = parameters.hFocusWindow;
    let previous = unsafe {
        SetWindowLongPtrW(
            hwnd,
            GWLP_WNDPROC,
            wnd_proc_detour as *const () as usize as isize,
        )
    };
    if previous == 0 {
        diagnostics::warn("overlay", "failed to install window input hook");
        return;
    }
    OLD_WND_PROC.store(previous as usize, Ordering::SeqCst);
    *app = Some(EguiDx9::init(
        device,
        hwnd,
        render_overlay,
        OverlayUiState::default(),
        false,
    ));
    diagnostics::info("overlay", "eGUI D3D9 renderer initialized");
}

unsafe extern "system" fn reset_detour(
    device: IDirect3DDevice9,
    parameters: *const D3DPRESENT_PARAMETERS,
) -> HRESULT {
    let reset = catch_unwind(AssertUnwindSafe(|| {
        APP.with_borrow_mut(|app| {
            if let Some(app) = app.as_mut() {
                app.pre_reset();
            }
        });
    }));
    if reset.is_err() {
        RENDER_FAILED.store(true, Ordering::SeqCst);
        diagnostics::error(
            "overlay",
            "eGUI reset handler panicked; overlay disabled for this session",
        );
    }
    let original: ResetFn = unsafe { std::mem::transmute(ORIGINAL_RESET.load(Ordering::SeqCst)) };
    unsafe { original(device, parameters) }
}

unsafe extern "system" fn wnd_proc_detour(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if message == WM_KEYUP && wparam.0 == VK_F10 {
        VISIBLE.fetch_xor(true, Ordering::SeqCst);
    }
    if VISIBLE.load(Ordering::Relaxed) {
        let _ = catch_unwind(AssertUnwindSafe(|| {
            APP.with_borrow_mut(|app| {
                if let Some(app) = app.as_mut() {
                    app.wnd_proc(message, wparam, lparam);
                }
            });
        }));
    }
    let previous = OLD_WND_PROC.load(Ordering::SeqCst);
    if previous == 0 {
        return LRESULT(0);
    }
    let previous: WNDPROC = unsafe { std::mem::transmute(previous) };
    unsafe { CallWindowProcW(previous, hwnd, message, wparam, lparam) }
}

fn render_overlay(ctx: &Context, state: &mut OverlayUiState) {
    let tabs = overlay::snapshot();
    if tabs.is_empty() {
        return;
    }
    state.selected = state.selected.min(tabs.len().saturating_sub(1));
    egui::Window::new("Laugh Tale SDK")
        .default_width(520.0)
        .show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                for (index, registered) in tabs.iter().enumerate() {
                    if ui
                        .selectable_label(state.selected == index, &registered.tab.title)
                        .on_hover_text(format!("{} / {}", registered.owner, registered.tab.id))
                        .clicked()
                    {
                        state.selected = index;
                    }
                }
            });
            ui.separator();
            egui::ScrollArea::vertical().show(ui, |ui| {
                render_tab(ui, &tabs[state.selected]);
            });
        });
}

fn render_tab(ui: &mut egui::Ui, registered: &RegisteredTab) {
    for widget in &registered.tab.widgets {
        match widget.kind.as_str() {
            "heading" => {
                ui.heading(widget.label.as_deref().unwrap_or_default());
            }
            "text" => {
                ui.label(
                    widget
                        .value
                        .as_deref()
                        .or(widget.label.as_deref())
                        .unwrap_or_default(),
                );
            }
            "keyValue" => {
                ui.horizontal(|ui| {
                    ui.strong(widget.label.as_deref().unwrap_or_default());
                    ui.monospace(widget.value.as_deref().unwrap_or_default());
                });
            }
            "separator" => {
                ui.separator();
            }
            "progress" => {
                let progress = widget.progress.unwrap_or_default();
                ui.add(
                    ProgressBar::new(progress).text(widget.label.as_deref().unwrap_or_default()),
                );
            }
            "button" => render_button(ui, registered, widget),
            _ => {}
        }
    }
}

fn render_button(ui: &mut egui::Ui, registered: &RegisteredTab, widget: &OverlayWidget) {
    if ui
        .button(widget.label.as_deref().unwrap_or("Button"))
        .clicked()
    {
        overlay::queue_action(OverlayAction {
            owner: registered.owner.clone(),
            tab_id: registered.tab.id.clone(),
            widget_id: widget.id.clone().unwrap_or_default(),
        });
    }
}
