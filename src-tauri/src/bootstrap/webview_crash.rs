use tauri::Manager;

pub(crate) fn attach(window: &tauri::WebviewWindow) {
    let app = window.app_handle().clone();
    if let Err(error) = window.with_webview(move |webview| platform::attach(webview, app)) {
        tracing::warn!(?error, "failed to watch the webview process");
    }
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
mod recovery_budget {
    use std::collections::VecDeque;
    use std::time::{Duration, Instant};

    const RECOVERY_WINDOW: Duration = Duration::from_secs(60);
    const MAX_RECOVERIES_PER_WINDOW: usize = 3;

    pub(super) fn try_spend(recoveries: &mut VecDeque<Instant>, now: Instant) -> bool {
        while recoveries
            .front()
            .is_some_and(|recovered_at| now.duration_since(*recovered_at) >= RECOVERY_WINDOW)
        {
            recoveries.pop_front();
        }
        recoveries.push_back(now);
        recoveries.len() <= MAX_RECOVERIES_PER_WINDOW
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn stops_recovering_after_repeated_crashes_within_the_window() {
            let mut recoveries = VecDeque::new();
            let start = Instant::now();
            for second in 0..MAX_RECOVERIES_PER_WINDOW as u64 {
                assert!(try_spend(
                    &mut recoveries,
                    start + Duration::from_secs(second)
                ));
            }
            assert!(!try_spend(&mut recoveries, start + Duration::from_secs(5)));
        }

        #[test]
        fn recovers_again_once_earlier_crashes_leave_the_window() {
            let mut recoveries = VecDeque::new();
            let start = Instant::now();
            for _ in 0..MAX_RECOVERIES_PER_WINDOW {
                assert!(try_spend(&mut recoveries, start));
            }
            assert!(try_spend(&mut recoveries, start + RECOVERY_WINDOW));
        }
    }
}

#[cfg(target_os = "linux")]
mod platform {
    use std::cell::RefCell;
    use std::collections::VecDeque;
    use std::time::Instant;

    use webkit2gtk::{WebProcessTerminationReason, WebViewExt};

    pub(super) fn attach(
        platform_webview: tauri::webview::PlatformWebview,
        _app: tauri::AppHandle,
    ) {
        let crashes = RefCell::new(VecDeque::new());
        platform_webview
            .inner()
            .connect_web_process_terminated(move |webview, reason| {
                let reason = match reason {
                    WebProcessTerminationReason::TerminatedByApi => return,
                    WebProcessTerminationReason::ExceededMemoryLimit => "exceeded memory limit",
                    WebProcessTerminationReason::Crashed => "crashed",
                    _ => "unknown",
                };
                if super::recovery_budget::try_spend(&mut crashes.borrow_mut(), Instant::now()) {
                    tracing::error!(reason, "webview web process terminated; reloading");
                    webview.reload();
                } else {
                    tracing::error!(
                        reason,
                        "webview web process keeps crashing; stopped reloading"
                    );
                }
            });
    }
}

#[cfg(target_os = "windows")]
mod platform {
    use std::collections::VecDeque;
    use std::sync::Mutex;
    use std::time::Instant;

    use tauri::Manager;
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        ICoreWebView2ProcessFailedEventArgs, ICoreWebView2ProcessFailedEventArgs2,
        COREWEBVIEW2_PROCESS_FAILED_KIND, COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED,
        COREWEBVIEW2_PROCESS_FAILED_KIND_GPU_PROCESS_EXITED,
        COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED,
        COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE,
        COREWEBVIEW2_PROCESS_FAILED_REASON, COREWEBVIEW2_PROCESS_FAILED_REASON_PROFILE_DELETED,
        COREWEBVIEW2_PROCESS_FAILED_REASON_TERMINATED,
    };
    use webview2_com::ProcessFailedEventHandler;
    use windows_core::Interface;

    static BROWSER_RECOVERIES: Mutex<VecDeque<Instant>> = Mutex::new(VecDeque::new());

    fn failure_reason(
        args: &ICoreWebView2ProcessFailedEventArgs,
    ) -> Option<COREWEBVIEW2_PROCESS_FAILED_REASON> {
        let args = args.cast::<ICoreWebView2ProcessFailedEventArgs2>().ok()?;
        let mut reason = COREWEBVIEW2_PROCESS_FAILED_REASON::default();
        // SAFETY: `args` is a live COM interface and `reason` is a valid out pointer for the
        // duration of the call.
        unsafe { args.Reason(&mut reason) }.ok()?;
        Some(reason)
    }

    fn recover_from_browser_exit(app: &tauri::AppHandle) {
        let window = app.get_webview_window("main");
        let Some(window) =
            window.filter(|_| !crate::commands::host::window::is_application_exit_started())
        else {
            tracing::warn!("webview browser process exited");
            return;
        };
        let present =
            window.is_visible().unwrap_or(false) && !window.is_minimized().unwrap_or(false);
        let within_budget = BROWSER_RECOVERIES
            .lock()
            .map(|mut recoveries| {
                super::recovery_budget::try_spend(&mut recoveries, Instant::now())
            })
            .unwrap_or(false);
        if !within_budget {
            tracing::error!("webview browser process keeps exiting; stopped rebuilding the window");
            return;
        }
        // WebView2 reports every browser process exit with an UNEXPECTED reason, so a crash
        // cannot be told apart from Windows ending it at shutdown; keep it below ERROR so it
        // stays out of the error log and telemetry.
        tracing::warn!("webview browser process exited; rebuilding the main window");
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            if let Err(error) = crate::bootstrap::rebuild_main_window(&app, present).await {
                tracing::warn!(error = %error, "failed to rebuild the main window after the webview browser process exited");
            }
        });
    }

    pub(super) fn attach(platform_webview: tauri::webview::PlatformWebview, app: tauri::AppHandle) {
        let handler = ProcessFailedEventHandler::create(Box::new(move |webview, args| {
            let Some(args) = args else {
                return Ok(());
            };
            let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
            // SAFETY: `args` is a live COM interface supplied by WebView2 for this callback and
            // `kind` is a valid out pointer for the duration of the call.
            unsafe { args.ProcessFailedKind(&mut kind)? };
            match kind {
                COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED => {
                    match failure_reason(&args) {
                        Some(
                            reason @ (COREWEBVIEW2_PROCESS_FAILED_REASON_TERMINATED
                            | COREWEBVIEW2_PROCESS_FAILED_REASON_PROFILE_DELETED),
                        ) => {
                            tracing::warn!(
                                reason = reason.0,
                                "webview render process was ended; reloading"
                            );
                        }
                        reason => {
                            tracing::error!(
                                reason = reason.map(|reason| reason.0),
                                "webview render process exited; reloading"
                            );
                        }
                    }
                    if let Some(webview) = webview {
                        // SAFETY: `webview` is the live sender interface passed to this callback.
                        unsafe { webview.Reload()? };
                    }
                }
                COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE => {
                    tracing::warn!("webview render process unresponsive");
                }
                COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED => {
                    recover_from_browser_exit(&app);
                }
                COREWEBVIEW2_PROCESS_FAILED_KIND_GPU_PROCESS_EXITED => {
                    tracing::warn!("webview GPU process exited");
                }
                other => {
                    tracing::warn!(kind = other.0, "webview child process failed");
                }
            }
            Ok(())
        }));
        let mut token = 0;
        // SAFETY: the controller and handler are live COM interfaces and `token` is a valid out
        // pointer; the registration lives as long as the webview.
        let result = unsafe {
            platform_webview
                .controller()
                .CoreWebView2()
                .and_then(|webview| webview.add_ProcessFailed(&handler, &mut token))
        };
        if let Err(error) = result {
            tracing::warn!(?error, "failed to watch the WebView2 processes");
        }
    }
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
mod platform {
    pub(super) fn attach(
        _platform_webview: tauri::webview::PlatformWebview,
        _app: tauri::AppHandle,
    ) {
    }
}
