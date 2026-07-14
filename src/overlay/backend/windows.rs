use crate::diagnostics;
use crate::overlay::{self, OverlayAction, OverlayWidget, RegisteredTab};
use egui::{Context, Event, Modifiers, PointerButton, ProgressBar, RawInput, Rect, pos2, vec2};
use egui_directx11::{Renderer, split_output};
use minhook::MinHook;
use std::cell::RefCell;
use std::ffi::c_void;
use std::mem::ManuallyDrop;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicUsize, Ordering};
use windows_061::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_061::Win32::Graphics::Direct3D11::{
    ID3D11Device, ID3D11DeviceContext, ID3D11RenderTargetView, ID3D11Texture2D,
};
use windows_061::Win32::Graphics::Dxgi::{
    CreateDXGIFactory, DXGI_SWAP_CHAIN_DESC, IDXGIFactory, IDXGISwapChain,
};
use windows_061::Win32::Graphics::Gdi::ScreenToClient;
use windows_061::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
use windows_061::Win32::UI::WindowsAndMessaging::{
    CallWindowProcW, GWLP_WNDPROC, GetClientRect, GetCursorPos, GetWindowLongPtrW, IDC_ARROW,
    LoadCursorW, SetCursor, SetWindowLongPtrW, ShowCursor, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_MBUTTONDOWN, WM_MBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_RBUTTONDOWN, WM_RBUTTONUP,
    WNDPROC,
};
use windows_061::core::{HRESULT, Interface};

const VK_F10: usize = 0x79;
const VK_LBUTTON: i32 = 0x01;
const VK_RBUTTON: i32 = 0x02;
const CREATE_SWAP_CHAIN_VTABLE_INDEX: usize = 10;
const PRESENT_VTABLE_INDEX: usize = 8;
const RESIZE_BUFFERS_VTABLE_INDEX: usize = 13;

type CreateSwapChainFn = unsafe extern "system" fn(
    *mut c_void,
    *mut c_void,
    *const DXGI_SWAP_CHAIN_DESC,
    *mut *mut c_void,
) -> HRESULT;
type PresentFn = unsafe extern "system" fn(*mut c_void, u32, u32) -> HRESULT;
type ResizeBuffersFn = unsafe extern "system" fn(*mut c_void, u32, u32, u32, i32, u32) -> HRESULT;

static STARTED: AtomicBool = AtomicBool::new(false);
static VISIBLE: AtomicBool = AtomicBool::new(false);
static OLD_WND_PROC: AtomicUsize = AtomicUsize::new(0);
static ORIGINAL_CREATE_SWAP_CHAIN: AtomicUsize = AtomicUsize::new(0);
static ORIGINAL_PRESENT: AtomicUsize = AtomicUsize::new(0);
static ORIGINAL_RESIZE_BUFFERS: AtomicUsize = AtomicUsize::new(0);
static RENDER_HOOKS_INSTALLED: AtomicBool = AtomicBool::new(false);
static RENDER_FAILED: AtomicBool = AtomicBool::new(false);
static F10_DOWN: AtomicBool = AtomicBool::new(false);
static PRESENT_SEEN: AtomicBool = AtomicBool::new(false);
static GAME_DEVICE: AtomicUsize = AtomicUsize::new(0);
static GAME_SWAP_CHAIN: AtomicUsize = AtomicUsize::new(0);
static CURSOR_SHOW_CALLS: AtomicI32 = AtomicI32::new(0);

thread_local! {
    static APP: RefCell<Option<Dx11App>> = const { RefCell::new(None) };
}

struct Dx11App {
    context: Context,
    renderer: Renderer,
    device_context: ID3D11DeviceContext,
    render_target: ID3D11RenderTargetView,
    window: HWND,
    ui: OverlayUiState,
    pointer_position: egui::Pos2,
    left_down: bool,
    right_down: bool,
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
        .name("ltsdk2-dxgi-overlay".to_string())
        .spawn(install_factory_hook_after_loader_unlock);
    if let Err(error) = spawn {
        STARTED.store(false, Ordering::SeqCst);
        diagnostics::error("overlay", format!("DXGI hook thread spawn failed: {error}"));
    }
}

fn install_factory_hook_after_loader_unlock() {
    if let Err(error) = unsafe { install_factory_hook() } {
        STARTED.store(false, Ordering::SeqCst);
        diagnostics::error("overlay", format!("DXGI factory hook failed: {error}"));
    }
}

unsafe fn install_factory_hook() -> Result<(), String> {
    let factory: IDXGIFactory =
        unsafe { CreateDXGIFactory() }.map_err(|error| format!("CreateDXGIFactory: {error}"))?;
    let vtable = unsafe { *(factory.as_raw() as *const *const usize) };
    let target = unsafe { *vtable.add(CREATE_SWAP_CHAIN_VTABLE_INDEX) } as *mut c_void;
    let original = unsafe { MinHook::create_hook(target, create_swap_chain_detour as *mut c_void) }
        .map_err(|error| format!("CreateSwapChain hook creation: {error}"))?;
    ORIGINAL_CREATE_SWAP_CHAIN.store(original as usize, Ordering::SeqCst);
    unsafe { MinHook::enable_hook(target) }
        .map_err(|error| format!("CreateSwapChain hook enable: {error}"))?;
    diagnostics::info("overlay", "DXGI CreateSwapChain capture hook installed");
    Ok(())
}

unsafe extern "system" fn create_swap_chain_detour(
    factory: *mut c_void,
    device: *mut c_void,
    description: *const DXGI_SWAP_CHAIN_DESC,
    swap_chain: *mut *mut c_void,
) -> HRESULT {
    let original: CreateSwapChainFn =
        unsafe { std::mem::transmute(ORIGINAL_CREATE_SWAP_CHAIN.load(Ordering::SeqCst)) };
    let result = unsafe { original(factory, device, description, swap_chain) };
    if result.is_ok() && !device.is_null() && !swap_chain.is_null() {
        unsafe { install_swap_chain_hooks(device, *swap_chain) };
    }
    result
}

unsafe fn install_swap_chain_hooks(device: *mut c_void, swap_chain: *mut c_void) {
    if swap_chain.is_null()
        || RENDER_HOOKS_INSTALLED
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
    {
        return;
    }
    GAME_DEVICE.store(device as usize, Ordering::SeqCst);
    GAME_SWAP_CHAIN.store(swap_chain as usize, Ordering::SeqCst);
    let vtable = unsafe { *(swap_chain as *const *const usize) };
    let present_target = unsafe { *vtable.add(PRESENT_VTABLE_INDEX) } as *mut c_void;
    let resize_target = unsafe { *vtable.add(RESIZE_BUFFERS_VTABLE_INDEX) } as *mut c_void;
    let installed = unsafe { install_present_hooks(present_target, resize_target) };
    match installed {
        Ok(()) => {
            let initialized = initialize_app(device, swap_chain);
            if let Err(error) = initialized {
                diagnostics::error(
                    "overlay",
                    format!("DX11 renderer initialization failed: {error}"),
                );
            }
            diagnostics::info(
                "overlay",
                "DXGI swap chain captured; Present hook installed",
            );
        }
        Err(error) => {
            RENDER_HOOKS_INSTALLED.store(false, Ordering::SeqCst);
            diagnostics::error(
                "overlay",
                format!("DXGI render hook installation failed: {error}"),
            );
        }
    }
}

unsafe fn install_present_hooks(
    present_target: *mut c_void,
    resize_target: *mut c_void,
) -> Result<(), minhook::MH_STATUS> {
    let present = unsafe { MinHook::create_hook(present_target, present_detour as *mut c_void)? };
    ORIGINAL_PRESENT.store(present as usize, Ordering::SeqCst);
    let resize =
        unsafe { MinHook::create_hook(resize_target, resize_buffers_detour as *mut c_void)? };
    ORIGINAL_RESIZE_BUFFERS.store(resize as usize, Ordering::SeqCst);
    unsafe {
        MinHook::queue_enable_hook(present_target)?;
        MinHook::queue_enable_hook(resize_target)?;
        MinHook::apply_queued()
    }
}

fn initialize_app(device: *mut c_void, swap_chain: *mut c_void) -> Result<(), String> {
    let borrowed_device = ManuallyDrop::new(unsafe { ID3D11Device::from_raw(device) });
    let device = (*borrowed_device).clone();
    let borrowed_swap_chain = ManuallyDrop::new(unsafe { IDXGISwapChain::from_raw(swap_chain) });
    let swap_chain = (*borrowed_swap_chain).clone();

    let device_context = unsafe { device.GetImmediateContext() }
        .map_err(|error| format!("immediate context: {error}"))?;
    let back_buffer: ID3D11Texture2D = unsafe { swap_chain.GetBuffer(0) }
        .map_err(|error| format!("swap-chain back buffer: {error}"))?;
    let mut render_target = None;
    unsafe { device.CreateRenderTargetView(&back_buffer, None, Some(&mut render_target)) }
        .map_err(|error| format!("render target view: {error}"))?;
    let render_target = render_target.ok_or_else(|| "render target unavailable".to_string())?;
    let renderer = Renderer::new(&device).map_err(|error| format!("egui renderer: {error}"))?;
    let description = unsafe { swap_chain.GetDesc() }
        .map_err(|error| format!("swap-chain description: {error}"))?;
    if description.OutputWindow.is_invalid() {
        return Err("swap chain has no output window".to_string());
    }
    install_window_hook(description.OutputWindow)?;
    APP.with_borrow_mut(|app| {
        *app = Some(Dx11App {
            context: Context::default(),
            renderer,
            device_context,
            render_target,
            window: description.OutputWindow,
            ui: OverlayUiState::default(),
            pointer_position: pos2(0.0, 0.0),
            left_down: false,
            right_down: false,
        });
    });
    diagnostics::info("overlay", "eGUI DX11 renderer initialized");
    Ok(())
}

fn install_window_hook(window: HWND) -> Result<(), String> {
    let detour = wnd_proc_detour as *const () as usize as isize;
    let current = unsafe { GetWindowLongPtrW(window, GWLP_WNDPROC) };
    if current == detour {
        return Ok(());
    }
    let previous = unsafe { SetWindowLongPtrW(window, GWLP_WNDPROC, detour) };
    if previous == 0 {
        return Err("window input hook failed".to_string());
    }
    OLD_WND_PROC.store(previous as usize, Ordering::SeqCst);
    Ok(())
}

unsafe extern "system" fn present_detour(
    swap_chain: *mut c_void,
    sync_interval: u32,
    flags: u32,
) -> HRESULT {
    if !PRESENT_SEEN.swap(true, Ordering::SeqCst) {
        diagnostics::info("overlay", "DXGI Present detour reached");
    }
    poll_visibility_shortcut();
    ensure_app();
    if VISIBLE.load(Ordering::Relaxed) && !RENDER_FAILED.load(Ordering::Relaxed) {
        let rendered = catch_unwind(AssertUnwindSafe(render_frame));
        if rendered.is_err() {
            RENDER_FAILED.store(true, Ordering::SeqCst);
            diagnostics::error("overlay", "eGUI DX11 renderer panicked; overlay disabled");
        }
    }
    let original: PresentFn =
        unsafe { std::mem::transmute(ORIGINAL_PRESENT.load(Ordering::SeqCst)) };
    unsafe { original(swap_chain, sync_interval, flags) }
}

fn poll_visibility_shortcut() {
    let down = unsafe { GetAsyncKeyState(VK_F10 as i32) } as u16 & 0x8000 != 0;
    let was_down = F10_DOWN.swap(down, Ordering::SeqCst);
    if down && !was_down {
        let visible = !VISIBLE.fetch_xor(true, Ordering::SeqCst);
        set_cursor_visible(visible);
        if visible {
            APP.with_borrow(|app| {
                if let Some(app) = app.as_ref() {
                    let _ = install_window_hook(app.window);
                }
            });
        }
        diagnostics::info(
            "overlay",
            format!("F10 visibility changed visible={visible}"),
        );
    }
}

fn set_cursor_visible(visible: bool) {
    if visible {
        let mut calls = 0;
        loop {
            calls += 1;
            if unsafe { ShowCursor(true) } >= 0 || calls >= 32 {
                break;
            }
        }
        CURSOR_SHOW_CALLS.store(calls, Ordering::SeqCst);
    } else {
        let calls = CURSOR_SHOW_CALLS.swap(0, Ordering::SeqCst);
        for _ in 0..calls {
            unsafe { ShowCursor(false) };
        }
    }
}

fn ensure_app() {
    let missing = APP.with_borrow(|app| app.is_none());
    if !missing {
        return;
    }
    let device = GAME_DEVICE.load(Ordering::SeqCst) as *mut c_void;
    let swap_chain = GAME_SWAP_CHAIN.load(Ordering::SeqCst) as *mut c_void;
    if device.is_null() || swap_chain.is_null() {
        return;
    }
    if let Err(error) = initialize_app(device, swap_chain) {
        diagnostics::error(
            "overlay",
            format!("DX11 renderer reinitialization failed: {error}"),
        );
    }
}

fn render_frame() {
    APP.with_borrow_mut(|app| {
        let Some(app) = app.as_mut() else {
            return;
        };
        let mut client = RECT::default();
        if unsafe { GetClientRect(app.window, &mut client) }.is_err() {
            return;
        }
        let width = (client.right - client.left).max(1) as f32;
        let height = (client.bottom - client.top).max(1) as f32;
        let events = poll_pointer_input(app);
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(width, height))),
            focused: true,
            events,
            ..Default::default()
        };
        let context = app.context.clone();
        let output = context.run(input, |ctx| render_overlay(ctx, &mut app.ui));
        let (renderer_output, _, _) = split_output(output);
        if let Err(error) = app.renderer.render(
            &app.device_context,
            &app.render_target,
            &context,
            renderer_output,
            1.0,
        ) {
            diagnostics::error("overlay", format!("eGUI DX11 render failed: {error}"));
            RENDER_FAILED.store(true, Ordering::SeqCst);
        }
    });
}

fn poll_pointer_input(app: &mut Dx11App) -> Vec<Event> {
    let mut events = Vec::with_capacity(3);
    let mut point = POINT::default();
    if unsafe { GetCursorPos(&mut point) }.is_ok()
        && unsafe { ScreenToClient(app.window, &mut point) }.as_bool()
    {
        app.pointer_position = pos2(point.x as f32, point.y as f32);
        events.push(Event::PointerMoved(app.pointer_position));
    }
    push_pointer_button(
        &mut events,
        app.pointer_position,
        PointerButton::Primary,
        VK_LBUTTON,
        &mut app.left_down,
    );
    push_pointer_button(
        &mut events,
        app.pointer_position,
        PointerButton::Secondary,
        VK_RBUTTON,
        &mut app.right_down,
    );
    if let Ok(cursor) = unsafe { LoadCursorW(None, IDC_ARROW) } {
        unsafe { SetCursor(Some(cursor)) };
    }
    events
}

fn push_pointer_button(
    events: &mut Vec<Event>,
    position: egui::Pos2,
    button: PointerButton,
    virtual_key: i32,
    previous: &mut bool,
) {
    let pressed = unsafe { GetAsyncKeyState(virtual_key) } as u16 & 0x8000 != 0;
    if pressed != *previous {
        events.push(Event::PointerButton {
            pos: position,
            button,
            pressed,
            modifiers: Modifiers::NONE,
        });
        *previous = pressed;
    }
}

unsafe extern "system" fn resize_buffers_detour(
    swap_chain: *mut c_void,
    buffer_count: u32,
    width: u32,
    height: u32,
    format: i32,
    flags: u32,
) -> HRESULT {
    APP.with_borrow_mut(|app| *app = None);
    diagnostics::info(
        "overlay",
        "DXGI buffers resized; renderer will be recreated",
    );
    let original: ResizeBuffersFn =
        unsafe { std::mem::transmute(ORIGINAL_RESIZE_BUFFERS.load(Ordering::SeqCst)) };
    unsafe { original(swap_chain, buffer_count, width, height, format, flags) }
}

unsafe extern "system" fn wnd_proc_detour(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if VISIBLE.load(Ordering::Relaxed)
        && matches!(
            message,
            WM_MOUSEMOVE
                | WM_LBUTTONDOWN
                | WM_LBUTTONUP
                | WM_RBUTTONDOWN
                | WM_RBUTTONUP
                | WM_MBUTTONDOWN
                | WM_MBUTTONUP
                | WM_MOUSEWHEEL
        )
    {
        return LRESULT(0);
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
            "number" => render_number(ui, registered, widget),
            "slider" => render_slider(ui, registered, widget),
            "checkbox" => render_checkbox(ui, registered, widget),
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
            number_value: None,
            checked: None,
        });
    }
}

fn render_number(ui: &mut egui::Ui, registered: &RegisteredTab, widget: &OverlayWidget) {
    let mut value = widget.number_value.unwrap_or_default();
    let response = ui.horizontal(|ui| {
        ui.label(widget.label.as_deref().unwrap_or_default());
        let mut input = egui::DragValue::new(&mut value);
        if let Some(step) = widget.step {
            input = input.speed(step);
        }
        if let (Some(min), Some(max)) = (widget.min, widget.max) {
            input = input.range(min..=max);
        }
        ui.add(input)
    });
    if response.inner.changed() {
        queue_control_action(registered, widget, Some(value), None);
    }
}

fn render_slider(ui: &mut egui::Ui, registered: &RegisteredTab, widget: &OverlayWidget) {
    let mut value = widget.number_value.unwrap_or_default();
    let min = widget.min.unwrap_or_default();
    let max = widget.max.unwrap_or(min);
    let mut slider =
        egui::Slider::new(&mut value, min..=max).text(widget.label.as_deref().unwrap_or_default());
    if let Some(step) = widget.step {
        slider = slider.step_by(step);
    }
    if ui.add(slider).changed() {
        queue_control_action(registered, widget, Some(value), None);
    }
}

fn render_checkbox(ui: &mut egui::Ui, registered: &RegisteredTab, widget: &OverlayWidget) {
    let mut checked = widget.checked.unwrap_or_default();
    if ui
        .checkbox(&mut checked, widget.label.as_deref().unwrap_or_default())
        .changed()
    {
        queue_control_action(registered, widget, None, Some(checked));
    }
}

fn queue_control_action(
    registered: &RegisteredTab,
    widget: &OverlayWidget,
    number_value: Option<f64>,
    checked: Option<bool>,
) {
    overlay::queue_action(OverlayAction {
        owner: registered.owner.clone(),
        tab_id: registered.tab.id.clone(),
        widget_id: widget.id.clone().unwrap_or_default(),
        number_value,
        checked,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlay_hooks_the_dxgi_factory_and_swap_chain() {
        assert_eq!(CREATE_SWAP_CHAIN_VTABLE_INDEX, 10);
        assert_eq!(PRESENT_VTABLE_INDEX, 8);
        assert_eq!(RESIZE_BUFFERS_VTABLE_INDEX, 13);
    }
}
