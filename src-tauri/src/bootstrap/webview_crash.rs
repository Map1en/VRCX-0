use tauri::Manager;

pub(crate) fn attach(window: &tauri::WebviewWindow) {
    let app = window.app_handle().clone();
    if let Err(error) = window.with_webview(move |webview| platform::attach(webview, app)) {
        tracing::warn!(?error, "failed to watch the webview process");
    }
}

#[cfg(target_os = "linux")]
mod platform {
    use webkit2gtk::{WebProcessTerminationReason, WebViewExt};

    pub(super) fn attach(
        platform_webview: tauri::webview::PlatformWebview,
        _app: tauri::AppHandle,
    ) {
        platform_webview
            .inner()
            .connect_web_process_terminated(|webview, reason| {
                let reason = match reason {
                    WebProcessTerminationReason::TerminatedByApi => return,
                    WebProcessTerminationReason::ExceededMemoryLimit => "exceeded memory limit",
                    WebProcessTerminationReason::Crashed => "crashed",
                    _ => "unknown",
                };
                tracing::error!(reason, "webview web process terminated; reloading");
                webview.reload();
            });
    }
}

#[cfg(target_os = "windows")]
mod platform {
    use std::time::{Duration, Instant};
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_PROCESS_FAILED_KIND, COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED,
        COREWEBVIEW2_PROCESS_FAILED_KIND_GPU_PROCESS_EXITED,
        COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED,
        COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE,
    };
    use webview2_com::ProcessFailedEventHandler;

    const RESTART_MIN_UPTIME: Duration = Duration::from_secs(60);

    pub(super) fn attach(platform_webview: tauri::webview::PlatformWebview, app: tauri::AppHandle) {
        let attached_at = Instant::now();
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
                    tracing::error!("webview render process exited; reloading");
                    if let Some(webview) = webview {
                        // SAFETY: `webview` is the live sender interface passed to this callback.
                        unsafe { webview.Reload()? };
                    }
                }
                COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE => {
                    tracing::error!("webview render process unresponsive");
                }
                COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED => {
                    // WebView2 cannot reload once its browser process is gone; the webview has to
                    // be recreated, so restart the app. Skip it right after startup to avoid a
                    // restart loop when the browser process keeps dying.
                    if attached_at.elapsed() < RESTART_MIN_UPTIME {
                        tracing::error!("webview browser process exited during startup");
                    } else {
                        tracing::error!("webview browser process exited; restarting");
                        app.request_restart();
                    }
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
