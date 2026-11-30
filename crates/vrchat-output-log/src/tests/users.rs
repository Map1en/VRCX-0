use super::*;

#[test]
fn logins_report_the_display_name_and_user_id() {
    assert_eq!(
        expect(&format!(
            "User Authenticated: Name (with) parens ({USER_ID})"
        )),
        LogEvent::Authenticated {
            display_name: "Name (with) parens".into(),
            user_id: USER_ID.into(),
        }
    );
    assert_eq!(
        expect(&format!(
            "[Authentication - ÎÍÎÏÏÌÍÌÏÏÍÏÎÌÌÏ] Preforming post login checks for 名前 ({USER_ID})"
        )),
        LogEvent::Authenticated {
            display_name: "名前".into(),
            user_id: USER_ID.into(),
        }
    );
    assert_eq!(
        expect("User Authenticated: Early Account (8JoV9XEdpo)"),
        LogEvent::Authenticated {
            display_name: "Early Account".into(),
            user_id: "8JoV9XEdpo".into(),
        }
    );
    for content in [
        "User Authenticated: Name",
        "User Authenticated: Name (grp_1)",
        "User Authenticated: Name (8JoV9XEdp)",
        "User Authenticated: Name (8JoV9XEdp_)",
        "User Authenticated: Name (usr_1",
        "[Behaviour] User Authenticated: Name (usr_1)",
        "[Authentication - x] Preforming post login checks for Name",
    ] {
        assert!(
            !matches!(event(content), Some(LogEvent::Authenticated { .. })),
            "{content:?}"
        );
    }
}

#[test]
fn players_joining_and_leaving_keep_display_names_and_filter_user_ids() {
    assert_eq!(
        expect(&format!(
            "[Behaviour] OnPlayerJoined Name (with) parens ({USER_ID})"
        )),
        LogEvent::PlayerJoined {
            display_name: "Name (with) parens".into(),
            user_id: Some(USER_ID.into()),
        }
    );
    assert_eq!(
        expect("[Behaviour] OnPlayerLeft ゲスト\u{200D}🧑\u{200D}🎤 (usr_1<script>)"),
        LogEvent::PlayerLeft {
            display_name: "ゲスト\u{200D}🧑\u{200D}🎤".into(),
            user_id: Some("usr_1script".into()),
        }
    );
    assert_eq!(
        expect("[Behaviour] OnPlayerJoined Legacy Name"),
        LogEvent::PlayerJoined {
            display_name: "Legacy Name".into(),
            user_id: None,
        }
    );
}

#[test]
fn player_user_ids_keep_only_id_characters() {
    assert_eq!(
        expect("[Behaviour] OnPlayerJoined Maple (usr_1234-5678~90:abc!?)"),
        LogEvent::PlayerJoined {
            display_name: "Maple".into(),
            user_id: Some("usr_1234-5678~90:abc".into()),
        }
    );
    assert_eq!(
        expect("[Behaviour] OnPlayerJoined Name) (usr_partial"),
        LogEvent::PlayerJoined {
            display_name: "Name)".into(),
            user_id: Some("usr_partial".into()),
        }
    );
    assert_eq!(
        expect("[Behaviour] OnPlayerJoined Name (!?)"),
        LogEvent::PlayerJoined {
            display_name: "Name".into(),
            user_id: None,
        }
    );
}

#[test]
fn player_markers_without_a_player_produce_no_event() {
    for content in [
        "[Behaviour] OnPlayerJoined",
        "[Behaviour] OnPlayerJoined ",
        "[Behaviour] OnPlayerLeft",
        "[Behaviour] OnPlayerLeft ",
        "[Behaviour] OnPlayerJoined: Example",
        "[Behaviour] OnPlayerLeft: Example",
        "[Behaviour] OnPlayerLeftRoom",
        "[Behaviour] OnPlayerJoinComplete Example",
        "[Behaviour] OnPlayerEnteredRoom Example",
    ] {
        assert!(
            !matches!(
                event(content),
                Some(LogEvent::PlayerJoined { .. } | LogEvent::PlayerLeft { .. })
            ),
            "{content:?}"
        );
    }
}

#[test]
fn legacy_lines_read_a_trailing_parenthesis_as_the_user_id() {
    assert_eq!(
        expect("[Behaviour] OnPlayerJoined Name (AFK)"),
        LogEvent::PlayerJoined {
            display_name: "Name".into(),
            user_id: Some("AFK".into()),
        }
    );
}

#[test]
fn very_long_display_names_are_kept_whole() {
    let name = "名".repeat(10_000);
    assert_eq!(
        expect(&format!("[Behaviour] OnPlayerJoined {name} ({USER_ID})")),
        LogEvent::PlayerJoined {
            display_name: name,
            user_id: Some(USER_ID.into()),
        }
    );
}

#[test]
fn avatar_switches_split_on_the_last_avatar_marker() {
    assert_eq!(
        expect("[Behaviour] Switching Name to avatar Avatar to avatar Final"),
        LogEvent::AvatarSwitching {
            display_name: "Name to avatar Avatar".into(),
            avatar_name: "Final".into(),
        }
    );
    assert_eq!(
        expect("[Behaviour] Switching A to avatar B [Behaviour] Switching C"),
        LogEvent::AvatarSwitching {
            display_name: "A".into(),
            avatar_name: "B [Behaviour] Switching C".into(),
        }
    );
    for content in [
        "[Behaviour] Switching Map",
        "[Behaviour] Switching to avatar X",
    ] {
        assert_eq!(event(content), None, "{content:?}");
    }
}

#[test]
fn avatar_pedestal_switches_report_the_display_name() {
    assert_eq!(
        expect("[Network Processing] RPC invoked SwitchAvatar on AvatarPedestal for 名前 Example"),
        LogEvent::AvatarPedestalSwitch {
            display_name: "名前 Example".into(),
        }
    );
    assert_eq!(
        event("[Network Processing] RPC invoked SwitchAvatar on Something for Example"),
        None
    );
}
