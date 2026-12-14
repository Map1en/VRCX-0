#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum VisibilityAction {
    Apply(bool),
    Defer,
    Ignore,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WindowMessage {
    Shown,
    Hidden,
    RestoreCommand,
    Minimized,
    Resized,
    DeferredSync,
}

fn visibility_action(message: WindowMessage, minimized: bool, visible: bool) -> VisibilityAction {
    match message {
        WindowMessage::Shown => VisibilityAction::Apply(!minimized),
        WindowMessage::Hidden | WindowMessage::Minimized => VisibilityAction::Defer,
        WindowMessage::RestoreCommand if minimized => VisibilityAction::Apply(true),
        WindowMessage::RestoreCommand => VisibilityAction::Ignore,
        WindowMessage::Resized | WindowMessage::DeferredSync => {
            VisibilityAction::Apply(visible && !minimized)
        }
    }
}

pub(crate) fn attach(window: &tauri::WebviewWindow) {
    let Ok(hwnd) = window.hwnd() else {
        return;
    };
    let hwnd = hwnd.0 as isize;
    if let Err(error) =
        window.with_webview(move |webview| platform::attach(hwnd, webview.controller()))
    {
        tracing::warn!(?error, "failed to sync webview visibility with the window");
    }
}

mod platform {
    use std::sync::OnceLock;

    use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Controller;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        IsIconic, IsWindowVisible, PostMessageW, RegisterWindowMessageW, SC_MAXIMIZE, SC_RESTORE,
        SIZE_MINIMIZED, WM_NCDESTROY, WM_SHOWWINDOW, WM_SIZE, WM_SYSCOMMAND,
    };

    use super::{visibility_action, VisibilityAction, WindowMessage};

    const SUBCLASS_ID: usize = 0x5643_5258_5649;

    struct VisibilitySync {
        controller: ICoreWebView2Controller,
    }

    impl VisibilitySync {
        fn apply(&self, visible: bool) {
            // SAFETY: the controller is a live COM interface owned by this subclass and is only
            // touched on the window's UI thread.
            if let Err(error) = unsafe { self.controller.SetIsVisible(visible) } {
                tracing::warn!(?error, visible, "failed to set webview visibility");
            }
        }
    }

    fn deferred_sync_message() -> u32 {
        static MESSAGE: OnceLock<u32> = OnceLock::new();
        *MESSAGE.get_or_init(|| {
            let name: Vec<u16> = "VRCX0.WebViewVisibilitySync\0".encode_utf16().collect();
            // SAFETY: `name` is a NUL-terminated UTF-16 string that outlives the call.
            unsafe { RegisterWindowMessageW(name.as_ptr()) }
        })
    }

    fn window_state(hwnd: HWND) -> (bool, bool) {
        // SAFETY: both calls only read the state of a window handle owned by this process.
        unsafe { (IsIconic(hwnd) != 0, IsWindowVisible(hwnd) != 0) }
    }

    fn classify(message: u32, wparam: WPARAM) -> Option<WindowMessage> {
        match message {
            WM_SHOWWINDOW if wparam != 0 => Some(WindowMessage::Shown),
            WM_SHOWWINDOW => Some(WindowMessage::Hidden),
            WM_SYSCOMMAND if matches!(wparam as u32 & 0xFFF0, SC_RESTORE | SC_MAXIMIZE) => {
                Some(WindowMessage::RestoreCommand)
            }
            WM_SIZE if wparam as u32 == SIZE_MINIMIZED => Some(WindowMessage::Minimized),
            WM_SIZE => Some(WindowMessage::Resized),
            other if other == deferred_sync_message() => Some(WindowMessage::DeferredSync),
            _ => None,
        }
    }

    pub(super) fn attach(hwnd: isize, controller: ICoreWebView2Controller) {
        let hwnd = hwnd as HWND;
        let sync = Box::new(VisibilitySync { controller });
        let (minimized, visible) = window_state(hwnd);
        sync.apply(visible && !minimized);
        let data = Box::into_raw(sync);
        // SAFETY: `hwnd` is the live main window on its UI thread; ownership of `data` passes to
        // the subclass and is reclaimed in WM_NCDESTROY.
        if unsafe { SetWindowSubclass(hwnd, Some(subclass_proc), SUBCLASS_ID, data as usize) } == 0
        {
            // SAFETY: the subclass was not installed, so `data` is still exclusively ours.
            drop(unsafe { Box::from_raw(data) });
            tracing::warn!("failed to subclass the main window for webview visibility");
        }
    }

    unsafe extern "system" fn subclass_proc(
        hwnd: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        _subclass_id: usize,
        data: usize,
    ) -> LRESULT {
        if message == WM_NCDESTROY {
            // SAFETY: WM_NCDESTROY is the last message this subclass receives; `data` was created
            // by `Box::into_raw` in `attach` and is released exactly once here.
            unsafe {
                RemoveWindowSubclass(hwnd, Some(subclass_proc), SUBCLASS_ID);
                drop(Box::from_raw(data as *mut VisibilitySync));
                return DefSubclassProc(hwnd, message, wparam, lparam);
            }
        }
        // SAFETY: `data` stays valid until WM_NCDESTROY, and the subclass only runs on the UI thread.
        let sync = unsafe { &*(data as *const VisibilitySync) };
        if let Some(kind) = classify(message, wparam) {
            let (minimized, visible) = window_state(hwnd);
            match visibility_action(kind, minimized, visible) {
                VisibilityAction::Apply(next) => sync.apply(next),
                VisibilityAction::Defer => {
                    // SAFETY: posting a registered message to our own live window.
                    unsafe { PostMessageW(hwnd, deferred_sync_message(), 0, 0) };
                }
                VisibilityAction::Ignore => {}
            }
            if kind == WindowMessage::DeferredSync {
                return 0;
            }
        }
        // SAFETY: forwarding the unchanged message to the next handler in the subclass chain.
        unsafe { DefSubclassProc(hwnd, message, wparam, lparam) }
    }
}

#[cfg(test)]
mod tests {
    use super::{visibility_action, VisibilityAction, WindowMessage};

    #[test]
    fn hides_the_webview_only_after_the_window_settles_hidden_or_minimized() {
        assert_eq!(
            visibility_action(WindowMessage::Hidden, false, true),
            VisibilityAction::Defer
        );
        assert_eq!(
            visibility_action(WindowMessage::Minimized, true, true),
            VisibilityAction::Defer
        );
        assert_eq!(
            visibility_action(WindowMessage::DeferredSync, false, false),
            VisibilityAction::Apply(false)
        );
        assert_eq!(
            visibility_action(WindowMessage::DeferredSync, true, true),
            VisibilityAction::Apply(false)
        );
    }

    #[test]
    fn keeps_the_webview_visible_when_a_hide_is_immediately_undone() {
        assert_eq!(
            visibility_action(WindowMessage::DeferredSync, false, true),
            VisibilityAction::Apply(true)
        );
    }

    #[test]
    fn shows_the_webview_before_the_window_appears_or_restores() {
        assert_eq!(
            visibility_action(WindowMessage::Shown, false, false),
            VisibilityAction::Apply(true)
        );
        assert_eq!(
            visibility_action(WindowMessage::RestoreCommand, true, true),
            VisibilityAction::Apply(true)
        );
        assert_eq!(
            visibility_action(WindowMessage::Resized, false, true),
            VisibilityAction::Apply(true)
        );
    }

    #[test]
    fn leaves_a_window_shown_minimized_hidden_and_ignores_restore_commands_when_not_minimized() {
        assert_eq!(
            visibility_action(WindowMessage::Shown, true, false),
            VisibilityAction::Apply(false)
        );
        assert_eq!(
            visibility_action(WindowMessage::RestoreCommand, false, true),
            VisibilityAction::Ignore
        );
    }
}
