use vrchat_location::{
    InstanceId, InstanceKind, InstanceLocation, Location, ParseLocationError, Segment,
};

const WORLD_ID: &str = "wrld_00000000-0000-4000-8000-000000000001";
const USER_ID: &str = "usr_00000000-0000-4000-8000-000000000002";
const GROUP_ID: &str = "grp_00000000-0000-4000-8000-000000000003";

fn instance(tag: &str) -> InstanceLocation<'_> {
    match Location::parse(tag) {
        Ok(Location::Instance(instance)) => instance,
        other => panic!("expected an instance for {tag:?}, got {other:?}"),
    }
}

fn describe(location: Location<'_>) -> String {
    match location {
        Location::Offline => "offline".into(),
        Location::Private => "hidden".into(),
        Location::Traveling => "traveling".into(),
        Location::Instance(InstanceLocation {
            world_id,
            instance_id,
            ..
        }) => {
            let kind = instance_id.kind();
            format!(
                "{world_id} #{} {} owner={:?} region={:?}",
                instance_id.name(),
                kind.instance_type(),
                kind.owner_id(),
                instance_id.region()
            )
        }
    }
}

#[test]
fn reads_every_instance_type_downstream_style() {
    let tags = [
        format!("{WORLD_ID}:1~region(jp)"),
        format!("{WORLD_ID}:2~hidden({USER_ID})~region(eu)"),
        format!("{WORLD_ID}:3~friends({USER_ID})~region(us)"),
        format!("{WORLD_ID}:4~private({USER_ID})~canRequestInvite~region(use)"),
        format!("{WORLD_ID}:5~group({GROUP_ID})~groupAccessType(plus)~region(jp)"),
    ];
    let described: Vec<_> = tags
        .iter()
        .map(|tag| describe(Location::parse(tag).unwrap()))
        .collect();
    assert_eq!(
        described,
        [
            format!("{WORLD_ID} #1 public owner=None region=Some(\"jp\")"),
            format!("{WORLD_ID} #2 hidden owner=Some(\"{USER_ID}\") region=Some(\"eu\")"),
            format!("{WORLD_ID} #3 friends owner=Some(\"{USER_ID}\") region=Some(\"us\")"),
            format!("{WORLD_ID} #4 private owner=Some(\"{USER_ID}\") region=Some(\"use\")"),
            format!("{WORLD_ID} #5 group owner=Some(\"{GROUP_ID}\") region=Some(\"jp\")"),
        ]
    );
    let invite_plus = instance(&tags[3]).instance_id;
    assert!(invite_plus.can_request_invite());
    assert!(matches!(
        invite_plus.kind(),
        InstanceKind::Private { owner_id: Some(id) } if id == USER_ID
    ));
    let group = instance(&tags[4]).instance_id;
    assert_eq!(group.group_access_type(), Some("plus"));
    assert!(matches!(group.kind(), InstanceKind::Group { .. }));
}

#[test]
fn sentinels_and_errors() {
    assert_eq!(describe(Location::parse("offline").unwrap()), "offline");
    assert_eq!(
        describe(Location::parse("private:private").unwrap()),
        "hidden"
    );
    assert_eq!(describe(Location::parse("traveling").unwrap()), "traveling");
    let error: ParseLocationError = Location::parse("").unwrap_err();
    let boxed: Box<dyn std::error::Error> = Box::new(error);
    assert!(!boxed.to_string().is_empty());
}

#[test]
fn standard_traits() {
    let tag = format!("{WORLD_ID}:1~nonce(n)~strict~ageGate");
    let location = Location::try_from(tag.as_str()).unwrap();
    assert_eq!(location.to_string(), tag);
    let Location::Instance(parsed) = location else {
        panic!("expected an instance");
    };
    assert_eq!(parsed.to_string(), tag);
    assert_eq!(AsRef::<str>::as_ref(&parsed), tag);
    let id: InstanceId<'_> = "1~nonce(n)~strict~ageGate".into();
    assert_eq!(parsed.instance_id, id);
    assert_eq!(id.to_string(), id.as_str());
    assert_eq!(AsRef::<str>::as_ref(&id), id.as_str());
    assert_eq!(id.nonce(), Some("n"));
    assert!(id.strict() && id.age_gate());
}

#[test]
fn segments_expose_every_piece() {
    let id = InstanceId::parse("1~region(jp)~future(x)~flag");
    let pieces: Vec<(&str, Option<&str>)> = id
        .segments()
        .map(
            |Segment {
                 qualifier, value, ..
             }| (qualifier, value),
        )
        .collect();
    assert_eq!(
        pieces,
        [
            ("region", Some("jp")),
            ("future", Some("x")),
            ("flag", None)
        ]
    );
}

fn owned_segments(instance_id: &str) -> impl Iterator<Item = Segment<'_>> {
    let id = InstanceId::parse(instance_id);
    id.segments()
}

#[test]
fn segments_outlive_the_instance_id_they_came_from() {
    let qualifiers: Vec<&str> = owned_segments("1~region(jp)~strict")
        .map(|segment| segment.qualifier)
        .collect();
    assert_eq!(qualifiers, ["region", "strict"]);
}

#[test]
fn segments_without_parentheses_have_no_value() {
    let id = InstanceId::parse("1~private~region~groupAccessType~nonce");
    assert_eq!(id.kind(), InstanceKind::Private { owner_id: None });
    assert_eq!(id.kind().owner_id(), None);
    assert_eq!(id.region(), None);
    assert_eq!(id.group_access_type(), None);
    assert_eq!(id.nonce(), None);
}

#[test]
fn not_done_input_is_not_trimmed_or_lowercased() {
    assert!(Location::parse(" offline").is_err());
    assert!(Location::parse("OFFLINE").is_err());
    assert!(Location::parse("offline".trim()).is_ok());
}

#[test]
fn not_done_text_without_a_colon_or_empty_text_is_an_error() {
    assert!(Location::parse("").is_err());
    assert!(Location::parse(WORLD_ID).is_err());
    assert!(WORLD_ID.starts_with("wrld_"));
}

#[test]
fn not_done_short_name_is_not_removed() {
    let tag = format!("{WORLD_ID}:12345&shortName=abc");
    assert_eq!(instance(&tag).instance_id.name(), "12345&shortName=abc");
    let (location, _) = tag.split_once("&shortName=").unwrap();
    assert_eq!(instance(location).instance_id.name(), "12345");
    let after_value = format!("{WORLD_ID}:12345~ageGate~region(jp)&shortName=abc");
    let id = instance(&after_value).instance_id;
    assert_eq!(id.region(), Some("jp"));
    assert!(id.age_gate());
    let after_flag = format!("{WORLD_ID}:12345~region(jp)~ageGate&shortName=abc");
    let id = instance(&after_flag).instance_id;
    assert_eq!(id.region(), Some("jp"));
    assert!(!id.age_gate());
}

#[test]
fn not_done_world_id_prefix_is_not_checked() {
    let local = instance("local:error_1");
    assert_eq!(local.world_id, "local");
    assert!(!local.world_id.starts_with("wrld_"));
}

#[test]
fn not_done_a_bare_sentinel_instance_id_is_an_instance_name() {
    let id = InstanceId::parse("private");
    assert_eq!(id.name(), "private");
    assert_eq!(id.kind(), InstanceKind::Public);
    assert_eq!(id.kind().instance_type(), "public");
}

#[test]
fn not_done_conflicting_owner_segments_use_a_fixed_precedence() {
    let id = InstanceId::parse("1~friends(a)~private(b)");
    assert_eq!(id.kind().owner_id(), Some("b"));
    let owners = id
        .segments()
        .filter(|segment| ["private", "friends", "hidden", "group"].contains(&segment.qualifier))
        .count();
    assert_eq!(owners, 2);
}
