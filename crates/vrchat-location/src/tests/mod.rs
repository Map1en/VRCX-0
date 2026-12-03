mod instance_id;
mod location;
mod robustness;

use crate::{InstanceId, InstanceKind, InstanceLocation, Location, ParseLocationError, Segment};

const WORLD_ID: &str = "wrld_00000000-0000-4000-8000-000000000001";
const USER_ID: &str = "usr_00000000-0000-4000-8000-000000000002";
const GROUP_ID: &str = "grp_00000000-0000-4000-8000-000000000003";

fn instance(tag: &str) -> InstanceLocation<'_> {
    match Location::parse(tag) {
        Ok(Location::Instance(instance)) => instance,
        other => panic!("expected an instance for {tag:?}, got {other:?}"),
    }
}

fn segment<'a>(qualifier: &'a str, value: Option<&'a str>) -> Segment<'a> {
    Segment { qualifier, value }
}
