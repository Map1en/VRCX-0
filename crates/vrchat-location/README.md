# vrchat-location

Parses VRChat location tags such as `wrld_…:12345~private(usr_…)~canRequestInvite~region(use)` and instance IDs into their world, instance type, owner, region and flags.

The crate only reads what the tag says. It has no dependencies, borrows the input, and keeps the original text so an instance can be written back byte for byte.

**Status:** early. While the version is below 1.0, minor versions may change the API.

## Installation

```sh
cargo add vrchat-location
```

## Usage

```rust
use vrchat_location::{InstanceKind, Location};

let tag = "wrld_00000000-0000-4000-8000-000000000001:12345~private(usr_00000000-0000-4000-8000-000000000002)~canRequestInvite~region(use)";

match Location::parse(tag) {
    Ok(Location::Instance(instance)) => {
        let id = instance.instance_id;
        assert_eq!(instance.world_id, "wrld_00000000-0000-4000-8000-000000000001");
        assert_eq!(id.name(), "12345");
        assert_eq!(id.kind().instance_type(), "private");
        assert!(matches!(id.kind(), InstanceKind::Private { owner_id: Some(_) }));
        assert!(id.can_request_invite());
        assert_eq!(id.region(), Some("use"));
        assert_eq!(instance.as_str(), tag);
    }
    Ok(Location::Offline | Location::Private | Location::Traveling) => {}
    Err(error) => println!("not a location: {error}"),
}
```

Use `InstanceId::parse` when you only have the instance part, for example the `instanceId` field of an API object.

`InstanceKind`, `InstanceLocation` and `Segment` are `#[non_exhaustive]`: match `InstanceKind` with a `_` arm and destructure the two structs with `..`. `Location` is not, so its four variants can be matched without one.

## What the tag gives you

| API field                                         | Tag                                                     | Accessor                                                                          |
| ------------------------------------------------- | ------------------------------------------------------- | --------------------------------------------------------------------------------- |
| `worldId`, `instanceId`, `location`               | `<worldId>:<instanceId>`                                | `InstanceLocation::world_id`, `::instance_id`, `::as_str()`                       |
| `name`                                            | text before the first `~`                               | `InstanceId::name()`                                                              |
| `type`, `ownerId`, `hidden`, `friends`, `private` | `~hidden(…)`, `~friends(…)`, `~private(…)`, `~group(…)` | `InstanceId::kind()`, `InstanceKind::instance_type()`, `InstanceKind::owner_id()` |
| `canRequestInvite`                                | `~canRequestInvite`                                     | `InstanceId::can_request_invite()`                                                |
| `groupAccessType`                                 | `~groupAccessType(…)`                                   | `InstanceId::group_access_type()`                                                 |
| `region`                                          | `~region(…)`                                            | `InstanceId::region()`                                                            |
| `nonce`                                           | `~nonce(…)`                                             | `InstanceId::nonce()`                                                             |
| `strict`                                          | `~strict`                                               | `InstanceId::strict()`                                                            |
| `ageGate`                                         | `~ageGate`                                              | `InstanceId::age_gate()`                                                          |

Region and group access type are returned as text rather than enums, because VRChat adds values over time. Every `~` piece, including ones the crate does not know, is available from `InstanceId::segments()`.

A public instance names no owner in its tag, so `owner_id()` is `None` for it, even though the API can return a user ID as its `ownerId`.

A public instance can have no `~region(…)` piece at all; `region()` is then `None`, and the default is up to you.

## Names in VRChat

The accessors return the tag's own words. VRChat's interface shows these names instead:

| Tag                                  | Accessors                                                 | Name in VRChat |
| ------------------------------------ | --------------------------------------------------------- | -------------- |
| no owner piece                       | `InstanceKind::Public`                                    | Public         |
| `~hidden(…)`                         | `InstanceKind::Hidden`                                    | Friends+       |
| `~friends(…)`                        | `InstanceKind::Friends`                                   | Friends        |
| `~private(…)`                        | `InstanceKind::Private`                                   | Invite         |
| `~private(…)~canRequestInvite`       | `InstanceKind::Private` and `can_request_invite()`        | Invite+        |
| `~group(…)~groupAccessType(members)` | `InstanceKind::Group`, `group_access_type()` is `members` | Group          |
| `~group(…)~groupAccessType(plus)`    | `InstanceKind::Group`, `group_access_type()` is `plus`    | Group+         |
| `~group(…)~groupAccessType(public)`  | `InstanceKind::Group`, `group_access_type()` is `public`  | Group Public   |

## What the crate does not do

| Not done                                                 | What you get                                                                                                                                                                            | What to do                                                                                                                         |
| -------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------- |
| Trimming or lowercasing                                  | `" offline"` and `"OFFLINE"` are errors                                                                                                                                                 | API values have no surrounding whitespace and lowercase sentinels; trim yourself if your source is unreliable                      |
| Text without `:`, or empty text                          | `Location::parse` returns an error                                                                                                                                                      | Empty means no value, such as `travelingToLocation` when not traveling. For a bare world ID, check for the `wrld_` prefix yourself |
| Removing `&shortName=…`                                  | It stays at the end of the instance ID: part of the name when there are no `~` pieces, dropped after a `)`, and a last piece without parentheses, such as `~ageGate`, is not recognized | It is a query parameter of launch URLs, not part of the tag; split the URL first                                                   |
| Checking the world ID                                    | `local:1` and `foo:bar` are instances                                                                                                                                                   | Check for the `wrld_` prefix if you need a real world                                                                              |
| Recognizing `offline` or `private` as a bare instance ID | `InstanceId::parse("private")` has the name `private` and kind `Public`                                                                                                                 | The community API documentation says an instance ID alone can be one of these; check before parsing, or parse the whole location   |
| Rejecting conflicting owner pieces                       | Not seen in real data; `kind()` uses `private`, then `friends`, then `hidden`, then `group`, and the rest stay in `segments()`                                                          | Count the owner pieces in `segments()` if you need strict validation                                                               |

A piece without parentheses, such as `~region`, counts as present but has no value: value accessors and the IDs in `InstanceKind` return `None`.

## License

Licensed under either of [Apache License, Version 2.0](https://github.com/Map1en/VRCX-0/blob/HEAD/crates/vrchat-location/LICENSE-APACHE) or [MIT license](https://github.com/Map1en/VRCX-0/blob/HEAD/crates/vrchat-location/LICENSE-MIT) at your option.
