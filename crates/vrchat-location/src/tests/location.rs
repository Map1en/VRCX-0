use super::*;

#[test]
fn sentinels_and_their_aliases_parse_to_their_variants() {
    for (tag, expected) in [
        ("offline", Location::Offline),
        ("offline:offline", Location::Offline),
        ("private", Location::Private),
        ("private:private", Location::Private),
        ("traveling", Location::Traveling),
        ("traveling:traveling", Location::Traveling),
    ] {
        assert_eq!(Location::parse(tag), Ok(expected), "{tag}");
    }
}

#[test]
fn sentinels_write_back_in_canonical_form() {
    assert_eq!(Location::Offline.to_string(), "offline");
    assert_eq!(Location::Private.to_string(), "private");
    assert_eq!(Location::Traveling.to_string(), "traveling");
    let alias = Location::parse("offline:offline").unwrap();
    assert_eq!(Location::parse(&alias.to_string()), Ok(alias));
}

#[test]
fn instance_splits_at_the_first_colon_and_keeps_the_original_text() {
    let tag = format!("{WORLD_ID}:1:2");
    let parsed = instance(&tag);
    assert_eq!(parsed.world_id, WORLD_ID);
    assert_eq!(parsed.instance_id.as_str(), "1:2");
    assert_eq!(parsed.as_str(), tag);
    assert_eq!(parsed.to_string(), tag);
    assert_eq!(parsed.as_ref(), tag);
    assert_eq!(Location::parse(&tag).unwrap().to_string(), tag);
}

#[test]
fn fails_only_for_empty_missing_separator_or_empty_parts() {
    for tag in ["", "wrld_x", "foo", ":", ":abc", "wrld_x:"] {
        let error = Location::parse(tag).expect_err(tag);
        assert!(!error.to_string().is_empty());
    }
}

#[test]
fn error_kinds_are_distinguishable() {
    let empty = Location::parse("").unwrap_err();
    let missing = Location::parse("wrld_x").unwrap_err();
    let world = Location::parse(":1").unwrap_err();
    let instance = Location::parse("wrld_x:").unwrap_err();
    assert_ne!(empty, missing);
    assert_ne!(world, instance);
    let boxed: Box<dyn std::error::Error> = Box::new(missing);
    assert!(boxed.to_string().contains(':'));
}

#[test]
fn input_is_matched_exactly_without_trimming_or_case_folding() {
    assert!(Location::parse(" offline ").is_err());
    assert!(Location::parse("OFFLINE").is_err());
    assert_eq!(
        Location::parse("Offline:offline").unwrap(),
        Location::Instance(instance("Offline:offline"))
    );
}

#[test]
fn world_id_is_not_checked() {
    let local = instance("local:1");
    assert_eq!(local.world_id, "local");
    assert_eq!(local.instance_id.name(), "1");
    assert_eq!(instance("foo:bar").world_id, "foo");
}

#[test]
fn short_name_is_not_removed() {
    let bare = instance("wrld_a:12345&shortName=x");
    assert_eq!(bare.instance_id.name(), "12345&shortName=x");
    let with_region = instance("wrld_a:12345~region(jp)&shortName=x");
    assert_eq!(with_region.instance_id.name(), "12345");
    assert_eq!(with_region.instance_id.region(), Some("jp"));
    assert_eq!(
        with_region.instance_id.segments().last(),
        Some(segment("region", Some("jp")))
    );
}

#[test]
fn try_from_matches_parse() {
    let tag = format!("{WORLD_ID}:12345");
    assert_eq!(Location::try_from(tag.as_str()), Location::parse(&tag));
    assert_eq!(Location::try_from(""), Location::parse(""));
}

#[test]
fn parses_a_full_real_world_shape() {
    let tag = format!(
        "{WORLD_ID}:05589~private({USER_ID})~canRequestInvite~region(use)~nonce(n)~strict~ageGate"
    );
    let parsed = instance(&tag);
    let id = parsed.instance_id;
    assert_eq!(id.name(), "05589");
    assert_eq!(
        id.kind(),
        InstanceKind::Private {
            owner_id: Some(USER_ID)
        }
    );
    assert!(id.can_request_invite());
    assert_eq!(id.region(), Some("use"));
    assert_eq!(id.nonce(), Some("n"));
    assert!(id.strict());
    assert!(id.age_gate());
}

#[test]
fn trait_impls_work_downstream_style() {
    let error: Result<Location<'_>, ParseLocationError> = "wrld_x".try_into();
    assert!(error.is_err());
    let id: InstanceId<'_> = "1~region(eu)".into();
    assert_eq!(format!("{id}"), "1~region(eu)");
}
