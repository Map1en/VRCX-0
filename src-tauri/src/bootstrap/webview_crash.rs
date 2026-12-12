pub(crate) fn attach(window: &tauri::WebviewWindow) {
    if let Err(error) = window.with_webview(platform::attach) {
        tracing::warn!(?error, "failed to watch the webview process");
    }
}

#[cfg(target_os = "linux")]
mod platform {
    use webkit2gtk::{WebProcessTerminationReason, WebViewExt};

    pub(super) fn attach(platform_webview: tauri::webview::PlatformWebview) {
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

    pub(super) fn attach(platform_webview: tauri::webview::PlatformWebview) {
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
                    // WebView2 reports every browser process exit with an UNEXPECTED reason, so a
                    // crash cannot be told apart from Windows ending it at shutdown; keep it below
                    // ERROR so it stays out of the error log and telemetry.
                    tracing::warn!("webview browser process exited");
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
    pub(super) fn attach(_platform_webview: tauri::webview::PlatformWebview) {}
}
