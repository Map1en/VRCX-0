use super::*;

#[test]
fn quit_lines_report_application_quit() {
    for content in [
        "VRCApplication: OnApplicationQuit at 12.5",
        "VRCApplication: HandleApplicationQuit at 12.5",
    ] {
        assert_eq!(expect(content), LogEvent::ApplicationQuit, "{content:?}");
    }
    assert_eq!(event("VRCApplication: OnApplicationPause"), None);
}

#[test]
fn vr_start_lines_report_the_headset_model_when_present() {
    assert_eq!(
        expect("Initializing VRSDK."),
        LogEvent::VrInitialized {
            headset_model: None,
        }
    );
    assert_eq!(
        expect("STEAMVR HMD Model: Meta Quest 3"),
        LogEvent::VrInitialized {
            headset_model: Some("Meta Quest 3".into()),
        }
    );
}

#[test]
fn vr_disabled_reports_desktop_mode() {
    assert_eq!(expect("VR Disabled"), LogEvent::DesktopMode);
}

#[test]
fn xr_initialization_failure_reports_desktop_mode() {
    assert_eq!(
        expect("Initializing XR Failed. Check Editor or Player log for details."),
        LogEvent::DesktopMode
    );
}

#[test]
fn osc_failures_report_the_reason() {
    assert_eq!(
        expect("Could not Start OSC: Address already in use"),
        LogEvent::OscStartFailed {
            reason: "Address already in use".into(),
        }
    );
}

#[test]
fn shader_keyword_limit_lines_are_reported() {
    assert_eq!(
        expect("Maximum number (384) of shader global keywords exceeded, keyword _X ignored."),
        LogEvent::ShaderKeywordLimitExceeded
    );
}

#[test]
fn audio_lines_report_configuration_changes_and_the_selected_device() {
    assert_eq!(
        expect("[Always] uSpeak: OnAudioConfigurationChanged - Device: False"),
        LogEvent::AudioConfigurationChanged
    );
    assert_eq!(
        expect("[Always] uSpeak: SetInputDevice 0 (2 total) 'マイク (USB Audio)'"),
        LogEvent::InputDeviceSet {
            device: "マイク (USB Audio)".into(),
        }
    );
    assert_eq!(
        expect("[Always] uSpeak: SetInputDevice 0 (2 total) '耳机麦克风"),
        LogEvent::InputDeviceSet {
            device: "耳机麦克风".into(),
        }
    );
    for content in [
        "[Always] uSpeak: SetInputDevice 0 (2 total) '",
        "[Always] uSpeak: SetInputDevice 0 without a device",
    ] {
        assert_eq!(event(content), None, "{content:?}");
    }
}

#[test]
fn audio_lines_are_read_with_and_without_the_always_tag() {
    for prefix in ["", "[Always] "] {
        assert_eq!(
            expect(&format!(
                "{prefix}uSpeak: OnAudioConfigurationChanged - devicesChanged = True, resetting mic..."
            )),
            LogEvent::AudioConfigurationChanged,
            "{prefix:?}"
        );
        assert_eq!(
            expect(&format!(
                "{prefix}uSpeak: SetInputDevice 0 (2 total) 'Headset Microphone (Example)'"
            )),
            LogEvent::InputDeviceSet {
                device: "Headset Microphone (Example)".into(),
            },
            "{prefix:?}"
        );
    }
    assert_eq!(
        expect("uSpeak: SetInputDevice 2 (4 total) 'Desk Mic'"),
        LogEvent::InputDeviceSet {
            device: "Desk Mic".into(),
        }
    );
}

#[test]
fn screenshots_report_the_saved_path() {
    assert_eq!(
        expect("[VRC Camera] Took screenshot to: C:\\Users\\Example\\Pictures\\VRChat\\写真.png"),
        LogEvent::Screenshot {
            path: "C:\\Users\\Example\\Pictures\\VRChat\\写真.png".into(),
        }
    );
}

#[test]
fn api_get_requests_report_the_url() {
    assert_eq!(
        expect("[API] [42] Sending Get request to https://api.example.test/1/users"),
        LogEvent::ApiGetRequest {
            url: "https://api.example.test/1/users".into(),
        }
    );
    assert_eq!(event("[API] [42] Sending Post request to x"), None);
}

#[test]
fn udon_exceptions_are_found_on_continuation_and_header_lines() {
    assert_eq!(
        recognize_continuation(
            "VRC.Udon.VM.UdonVMException: An exception occurred. ---> VRC.Udon.VM.UdonVMException: inner"
        ),
        Some(LogEvent::UdonException {
            message: "inner".into(),
        })
    );
    assert_eq!(
        expect("[Behaviour] OnPlayerJoined X ---> VRC.Udon.VM.UdonVMException: inner"),
        LogEvent::UdonException {
            message: "inner".into(),
        }
    );
    assert_eq!(recognize_continuation("VRC.Udon.VM.UdonVMException"), None);
    assert_eq!(recognize_continuation("   at Example.Method ()"), None);
}
