use super::*;
use proptest::prelude::*;

const SENTINELS: [&str; 6] = [
    "offline",
    "offline:offline",
    "private",
    "private:private",
    "traveling",
    "traveling:traveling",
];

fn exercise(id: InstanceId<'_>) {
    let kind = id.kind();
    let _ = (kind.instance_type(), kind.owner_id());
    let _ = (id.name(), id.region(), id.group_access_type(), id.nonce());
    let _ = (id.can_request_invite(), id.strict(), id.age_gate());
    for segment in id.segments() {
        assert!(id.as_str().contains(segment.qualifier));
    }
}

fn tag_like() -> impl Strategy<Value = String> {
    prop_oneof![
        any::<String>(),
        "[a-z_:~()&= ]{0,40}",
        "(wrld_a|local|offline|private|traveling|)(:|::|)[0-9a-z]{0,5}(~(hidden|private|friends|group|groupAccessType|region|nonce|canRequestInvite|strict|ageGate|foo)(\\([a-z_]{0,5}\\)?)?){0,6}",
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2048))]

    #[test]
    fn instance_ids_never_fail_and_round_trip(raw in tag_like()) {
        let id = InstanceId::parse(&raw);
        prop_assert_eq!(id.as_str(), raw.as_str());
        prop_assert_eq!(id.to_string(), raw.clone());
        prop_assert!(!id.name().contains('~'));
        prop_assert_eq!(id.segments().count(), raw.matches('~').count());
        exercise(id);
    }

    #[test]
    fn locations_never_panic_and_instances_round_trip(raw in tag_like()) {
        match Location::parse(&raw) {
            Ok(Location::Instance(instance)) => {
                prop_assert_eq!(instance.as_str(), raw.as_str());
                prop_assert_eq!(Location::Instance(instance).to_string(), raw.clone());
                prop_assert!(!instance.world_id.is_empty());
                prop_assert!(!instance.instance_id.as_str().is_empty());
                prop_assert!(!instance.world_id.contains(':'));
                prop_assert_eq!(
                    format!("{}:{}", instance.world_id, instance.instance_id.as_str()),
                    raw.clone()
                );
                exercise(instance.instance_id);
            }
            Ok(sentinel) => {
                prop_assert!(SENTINELS.contains(&raw.as_str()));
                let canonical = sentinel.to_string();
                prop_assert_eq!(Location::parse(&canonical), Ok(sentinel));
            }
            Err(_) => {
                let has_parts = raw
                    .split_once(':')
                    .is_some_and(|(world, instance)| !world.is_empty() && !instance.is_empty());
                prop_assert!(!has_parts);
            }
        }
    }
}
