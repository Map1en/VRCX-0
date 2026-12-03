use std::path::Path;

use vrchat_location::{InstanceKind, Location};

const KNOWN_QUALIFIERS: [&str; 10] = [
    "hidden",
    "friends",
    "private",
    "group",
    "groupAccessType",
    "canRequestInvite",
    "region",
    "nonce",
    "strict",
    "ageGate",
];

const NULL: &str = "\\N";

fn field<'a>(columns: &[&'a str], index: usize) -> Option<&'a str> {
    Some(columns[index]).filter(|value| *value != NULL)
}

fn flag(value: Option<&str>) -> Option<bool> {
    value.map(|value| value == "true")
}

#[test]
fn parsed_fields_match_the_api_instance_object() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus/instances.tsv");
    let corpus = std::fs::read_to_string(&path).unwrap();
    let mut checked = 0;
    for line in corpus.lines().filter(|line| !line.starts_with('#')) {
        let columns: Vec<&str> = line.split('\t').collect();
        assert_eq!(columns.len(), 12, "{line}");
        let tag = columns[0];
        let Ok(Location::Instance(instance)) = Location::parse(tag) else {
            panic!("{tag} is not an instance");
        };
        let id = instance.instance_id;
        let kind = id.kind();
        assert_eq!(instance.as_str(), tag);
        if let Some(world_id) = field(&columns, 1) {
            assert_eq!(instance.world_id, world_id, "{tag}");
        }
        if let Some(instance_id) = field(&columns, 2) {
            assert_eq!(id.as_str(), instance_id, "{tag}");
        }
        if let Some(name) = field(&columns, 3) {
            assert_eq!(id.name(), name, "{tag}");
        }
        if let Some(instance_type) = field(&columns, 4) {
            assert_eq!(kind.instance_type(), instance_type, "{tag}");
        }
        match (field(&columns, 5), kind) {
            (_, InstanceKind::Public) => assert_eq!(kind.owner_id(), None, "{tag}"),
            (Some(owner_id), _) => assert_eq!(kind.owner_id(), Some(owner_id), "{tag}"),
            (None, _) => {}
        }
        if let Some(can_request_invite) = flag(field(&columns, 6)) {
            assert_eq!(id.can_request_invite(), can_request_invite, "{tag}");
        }
        if let Some(group_access_type) = field(&columns, 7) {
            assert_eq!(id.group_access_type(), Some(group_access_type), "{tag}");
        }
        if let (Some(region), true) = (field(&columns, 8), tag.contains("~region(")) {
            assert_eq!(id.region(), Some(region), "{tag}");
        }
        if let Some(strict) = flag(field(&columns, 9)) {
            assert_eq!(id.strict(), strict, "{tag}");
        }
        assert_eq!(
            id.age_gate(),
            flag(field(&columns, 10)).unwrap_or(false),
            "{tag}"
        );
        if let Some(nonce) = field(&columns, 11) {
            assert_eq!(id.nonce(), Some(nonce), "{tag}");
        }
        checked += 1;
    }
    assert!(checked > 0);
}

#[test]
fn redacted_real_locations_parse_as_expected() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus/tags.txt");
    let corpus = std::fs::read_to_string(&path).unwrap();
    let mut checked = 0;
    for (index, line) in corpus.lines().enumerate() {
        if line.starts_with('#') {
            continue;
        }
        let (expected, tag) = line
            .split_once('\t')
            .unwrap_or_else(|| panic!("line {} has no tab", index + 1));
        let parsed = Location::parse(tag);
        match (expected, parsed) {
            ("instance", Ok(Location::Instance(instance))) => {
                assert_eq!(instance.as_str(), tag);
                for segment in instance.instance_id.segments() {
                    assert!(
                        KNOWN_QUALIFIERS.contains(&segment.qualifier),
                        "line {}: unknown qualifier {:?}",
                        index + 1,
                        segment.qualifier
                    );
                }
            }
            ("offline", Ok(Location::Offline))
            | ("private", Ok(Location::Private))
            | ("traveling", Ok(Location::Traveling))
            | ("err", Err(_)) => {}
            (expected, parsed) => {
                panic!("line {}: expected {expected}, got {parsed:?}", index + 1)
            }
        }
        checked += 1;
    }
    assert!(checked > 0);
}
