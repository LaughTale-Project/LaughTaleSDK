#[cfg(windows)]
mod windows;

pub(super) fn start() {
    #[cfg(windows)]
    windows::start();
}
