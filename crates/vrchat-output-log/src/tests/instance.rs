use super::*;

#[test]
fn instance_events_are_stateless_and_correlated_by_instance_state() {
    assert_eq!(
        expect("[Behaviour] Entering Room: 夜の屋上 🌙"),
        LogEvent::InstanceEntering {
            world_name: "夜の屋上 🌙".into(),
        }
    );
    assert_eq!(
        expect("[Behaviour] Joining wrld_abc:123~region(jp)/extra"),
        LogEvent::InstanceJoining {
            location: "wrld_abc:123~region(jp)/extra".into(),
        }
    );

    let mut instance = InstanceState::default();
    assert_eq!(
        observe_all(
            &mut instance,
            &[
                "[Behaviour] Entering Room: 夜の屋上 🌙",
                "[Behaviour] Joining wrld_abc:123",
                "[Behaviour] Destination fetching: wrld_next:2",
                "[Behaviour] OnLeftRoom",
                "[Behaviour] OnLeftRoom",
            ],
        ),
        vec![
            InstanceTransition::Joined {
                location: "wrld_abc:123".into(),
                world_name: Some("夜の屋上 🌙".into()),
            },
            InstanceTransition::Left {
                traveling_to_location: Some("wrld_next:2".into()),
            },
            InstanceTransition::Left {
                traveling_to_location: None
            },
        ]
    );
}

#[test]
fn leaving_an_instance_forgets_its_world_name() {
    let mut instance = InstanceState::default();
    assert_eq!(
        observe_all(
            &mut instance,
            &[
                "[Behaviour] Entering Room: First",
                "[Behaviour] Joining wrld_first:1",
                "[Behaviour] OnLeftRoom",
                "[Behaviour] Joining wrld_second:2",
            ],
        )
        .last(),
        Some(&InstanceTransition::Joined {
            location: "wrld_second:2".into(),
            world_name: None,
        })
    );
}

#[test]
fn joining_without_entering_has_no_world_name() {
    let mut instance = InstanceState::default();
    assert_eq!(
        observe_all(&mut instance, &["[Behaviour] Joining wrld_abc:123"]),
        vec![InstanceTransition::Joined {
            location: "wrld_abc:123".into(),
            world_name: None,
        }]
    );
}

#[test]
fn joining_a_friend_or_creating_a_room_is_not_an_instance_join() {
    for content in [
        "[Behaviour] Joining friend: Example",
        "[Behaviour] Joining or Creating Room: wrld_abc:123",
    ] {
        assert_eq!(event(content), None, "{content:?}");
    }
}

#[test]
fn portal_lines_report_a_portal_spawn() {
    assert_eq!(
        expect("[Behaviour] Instantiated a (Clone [800004] Portals/PortalInternalDynamic)"),
        LogEvent::PortalSpawned
    );
}

#[test]
fn failed_joins_report_the_detail() {
    assert_eq!(
        expect("[Behaviour] Failed to join instance wrld_abc:1 due to full"),
        LogEvent::InstanceJoinFailed {
            detail: "wrld_abc:1 due to full".into(),
        }
    );
}

#[test]
fn unresponsive_masters_report_a_blocked_join() {
    assert_eq!(
        expect("[Behaviour] Master is not sending any events! Moving to a new instance."),
        LogEvent::InstanceJoinBlocked
    );
    assert_eq!(event("[Behaviour] Master is not sending any events!"), None);
}

#[test]
fn instance_resets_report_the_message_after_the_tag() {
    assert_eq!(
        expect("[ModerationManager] This instance will be reset in 60 minutes"),
        LogEvent::InstanceResetScheduled {
            message: "This instance will be reset in 60 minutes".into(),
        }
    );
}
