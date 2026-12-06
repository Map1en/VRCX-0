use std::io;
use std::thread::JoinHandle;

pub fn spawn_background_thread<T, F>(name: &str, work: F) -> io::Result<JoinHandle<T>>
where
    T: Send + 'static,
    F: FnOnce() -> T + Send + 'static,
{
    std::thread::Builder::new()
        .name(name.to_string())
        .spawn(move || {
            lower_current_thread_priority();
            work()
        })
}

#[cfg(windows)]
fn lower_current_thread_priority() {
    use windows_sys::Win32::System::Threading::{
        GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL,
    };
    if unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL) } == 0 {
        tracing::debug!(error = %io::Error::last_os_error(), "failed to lower background thread priority");
    }
}

#[cfg(target_os = "linux")]
fn lower_current_thread_priority() {
    if unsafe { libc::setpriority(libc::PRIO_PROCESS, 0, 10) } != 0 {
        tracing::debug!(error = %io::Error::last_os_error(), "failed to lower background thread priority");
    }
}

#[cfg(target_os = "macos")]
fn lower_current_thread_priority() {
    if unsafe { libc::setpriority(libc::PRIO_DARWIN_THREAD, 0, libc::PRIO_DARWIN_BG) } != 0 {
        tracing::debug!(error = %io::Error::last_os_error(), "failed to lower background thread priority");
    }
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
fn lower_current_thread_priority() {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_work_and_returns_its_result() {
        let handle = spawn_background_thread("background-test", || 21 * 2).unwrap();
        assert_eq!(handle.join().unwrap(), 42);
    }
}
