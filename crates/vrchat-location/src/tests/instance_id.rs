use super::*;

fn kind(instance_id: &str) -> InstanceKind<'_> {
    InstanceId::parse(instance_id).kind()
}

#[test]
fn never_fails_and_keeps_the_original_text() {
    for raw in [
        "", "~", "12345", "private", "offline", "(", ")(", "a~b(c)~~",
    ] {
        let id = InstanceId::parse(raw);
        assert_eq!(id.as_str(), raw);
        assert_eq!(id.to_string(), raw);
        assert_eq!(id.as_ref(), raw);
        assert_eq!(InstanceId::from(raw), id);
    }
}

#[test]
fn a_bare_sentinel_instance_id_reads_as_an_instance_name() {
    let id = InstanceId::parse("private");
    assert_eq!(id.name(), "private");
    assert_eq!(id.kind(), InstanceKind::Public);
}

#[test]
fn each_owner_segment_sets_its_kind() {
    assert_eq!(kind("1"), InstanceKind::Public);
    assert_eq!(
        kind(&format!("1~hidden({USER_ID})")),
        InstanceKind::Hidden {
            owner_id: Some(USER_ID)
        }
    );
    assert_eq!(
        kind(&format!("1~friends({USER_ID})")),
        InstanceKind::Friends {
            owner_id: Some(USER_ID)
        }
    );
    assert_eq!(
        kind(&format!("1~private({USER_ID})")),
        InstanceKind::Private {
            owner_id: Some(USER_ID)
        }
    );
    assert_eq!(
        kind(&format!("1~group({GROUP_ID})")),
        InstanceKind::Group {
            group_id: Some(GROUP_ID)
        }
    );
}

#[test]
fn instance_type_matches_the_api_values() {
    for (instance_id, expected) in [
        ("1", "public"),
        ("1~hidden(u)", "hidden"),
        ("1~friends(u)", "friends"),
        ("1~private(u)", "private"),
        ("1~group(g)", "group"),
    ] {
        assert_eq!(kind(instance_id).instance_type(), expected, "{instance_id}");
    }
}

#[test]
fn owner_id_follows_the_api_owner_id() {
    assert_eq!(kind("1").owner_id(), None);
    assert_eq!(kind("1~hidden(u)").owner_id(), Some("u"));
    assert_eq!(kind("1~friends(u)").owner_id(), Some("u"));
    assert_eq!(kind("1~private(u)").owner_id(), Some("u"));
    assert_eq!(kind("1~group(g)").owner_id(), Some("g"));
}

#[test]
fn owner_segments_take_precedence_private_friends_hidden_group() {
    let id = InstanceId::parse("1~friends(a)~private(b)");
    assert_eq!(
        id.kind(),
        InstanceKind::Private {
            owner_id: Some("b")
        }
    );
    assert!(id.segments().any(|s| s == segment("friends", Some("a"))));
    assert_eq!(
        kind("1~hidden(a)~friends(b)"),
        InstanceKind::Friends {
            owner_id: Some("b")
        }
    );
    assert_eq!(
        kind("1~group(g)~hidden(a)"),
        InstanceKind::Hidden {
            owner_id: Some("a")
        }
    );
}

#[test]
fn the_last_repeated_qualifier_wins() {
    let id = InstanceId::parse("1~region(us)~region(jp)~private(a)~private(b)");
    assert_eq!(id.region(), Some("jp"));
    assert_eq!(
        id.kind(),
        InstanceKind::Private {
            owner_id: Some("b")
        }
    );
    assert_eq!(InstanceId::parse("1~region(jp)~region").region(), None);
}

#[test]
fn value_is_between_the_first_open_and_last_close_paren() {
    let id = InstanceId::parse("1~region(eu)x~nonce(a(b)c)");
    assert_eq!(id.region(), Some("eu"));
    assert_eq!(id.nonce(), Some("a(b)c"));
}

#[test]
fn a_piece_without_a_matching_pair_is_all_qualifier() {
    let segments: Vec<_> = InstanceId::parse("1~region(jp~a)b(c~()~(v)~")
        .segments()
        .collect();
    assert_eq!(
        segments,
        vec![
            segment("region(jp", None),
            segment("a)b(c", None),
            segment("", Some("")),
            segment("", Some("v")),
            segment("", None),
        ]
    );
    assert_eq!(InstanceId::parse("1~region(jp").region(), None);
}

#[test]
fn a_segment_without_parentheses_is_present_but_has_no_value() {
    assert_eq!(kind("1~private"), InstanceKind::Private { owner_id: None });
    assert_eq!(kind("1~hidden"), InstanceKind::Hidden { owner_id: None });
    assert_eq!(kind("1~friends"), InstanceKind::Friends { owner_id: None });
    assert_eq!(kind("1~group"), InstanceKind::Group { group_id: None });
    let id = InstanceId::parse("1~region~groupAccessType~nonce");
    assert_eq!(id.region(), None);
    assert_eq!(id.group_access_type(), None);
    assert_eq!(id.nonce(), None);
    assert_eq!(id.segments().next(), Some(segment("region", None)));
}

#[test]
fn empty_parentheses_give_an_empty_value() {
    let id = InstanceId::parse("1~region()~private()");
    assert_eq!(id.region(), Some(""));
    assert_eq!(id.kind(), InstanceKind::Private { owner_id: Some("") });
}

#[test]
fn flags_are_present_with_or_without_a_value_on_any_type() {
    let id = InstanceId::parse("1~friends(a)~canRequestInvite~strict(x)~ageGate()");
    assert!(id.can_request_invite());
    assert!(id.strict());
    assert!(id.age_gate());
    let plain = InstanceId::parse("1~region(us)");
    assert!(!plain.can_request_invite());
    assert!(!plain.strict());
    assert!(!plain.age_gate());
}

#[test]
fn group_access_type_is_read_without_a_group_segment() {
    let id = InstanceId::parse("1~private(u)~groupAccessType(public)");
    assert_eq!(id.group_access_type(), Some("public"));
    assert_eq!(
        id.kind(),
        InstanceKind::Private {
            owner_id: Some("u")
        }
    );
    assert_eq!(
        InstanceId::parse("1~group(g)~groupAccessType(members)").group_access_type(),
        Some("members")
    );
}

#[test]
fn name_is_the_text_before_the_first_tilde() {
    assert_eq!(InstanceId::parse("12345~region(jp)").name(), "12345");
    assert_eq!(InstanceId::parse("~region(jp)").name(), "");
    assert_eq!(InstanceId::parse("custom name").name(), "custom name");
}

#[test]
fn unknown_qualifiers_stay_in_order() {
    let segments: Vec<_> = InstanceId::parse("1~foo(bar)~region(jp)~baz")
        .segments()
        .collect();
    assert_eq!(
        segments,
        vec![
            segment("foo", Some("bar")),
            segment("region", Some("jp")),
            segment("baz", None),
        ]
    );
}
