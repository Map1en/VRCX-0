# vrchat-output-log

Recognizes events in VRChat `output_log_*.txt` files.

The recognizers cover lines written by the VRChat client and the components it ships with. There are no recognizers for lines printed by worlds, world prefabs or other third-party scripts.

The crate only reports what the log says; the log does not record a time zone. Removing duplicates, filtering, turning events into messages and storing them are left to the caller.

**Status:** early. While the version is below 1.0, minor versions may change the API.

## Installation

```sh
cargo add vrchat-output-log
```

## Usage

```rust
use vrchat_output_log::{
    recognize, recognize_continuation, InstanceState, InstanceTransition, LogEvent, LogLine,
};

let log = "2026.01.02 03:04:05 Debug      -  [Behaviour] Entering Room: Example World
2026.01.02 03:04:06 Debug      -  [Behaviour] Joining wrld_00000000-0000-4000-8000-000000000001:1
2026.01.02 03:04:07 Debug      -  [Behaviour] OnPlayerJoined Example (usr_00000000-0000-4000-8000-000000000001)";

let mut instance = InstanceState::default();
for raw in log.lines() {
    let event = match LogLine::parse(raw) {
        Some(line) => recognize(&line),
        None => recognize_continuation(raw),
    };
    let Some(event) = event else { continue };
    if let Some(InstanceTransition::Joined { location, world_name, .. }) = instance.observe(&event) {
        println!("joined {location} ({world_name:?})");
    }
    if let LogEvent::PlayerJoined { display_name, .. } = &event {
        println!("{display_name} joined");
    }
}
```

Every line either has a header, which `LogLine::parse` reads, or continues the previous one, which only `recognize_continuation` looks at. Continuation lines carry no time of their own.

Events can only be obtained by parsing log text: `LogEvent`, its variants and `LogLine` are `#[non_exhaustive]`, so new events and fields can be added without a breaking release.

The format changes between client builds without notice. Treat every event as what the log says, not as a verified fact: worlds can write arbitrary lines into the same file.

## Events

`LogEvent` names use VRChat API terms, such as instance and location, even where the log says "room". Each variant's documentation names the line it comes from.

- **Instances:** `InstanceEntering`, `InstanceJoining`, `InstanceLeft`, `Traveling`, `InstanceJoinFailed`, `InstanceJoinBlocked`, `InstanceResetScheduled`, `PortalSpawned`
- **Users:** `Authenticated`, `PlayerJoined`, `PlayerLeft`, `AvatarSwitching`, `AvatarPedestalSwitch`
- **Notifications:** `NotificationReceived`
- **Moderation:** `VoteKickInitiated`, `VoteKickSucceeded`, `ExecutiveMessage`
- **Inventory:** `StickerSpawned`
- **Video players:** `VideoUrlResolving`, `VideoError`
- **String and image downloads:** `ResourceLoad`
- **Client:** `ApplicationQuit`, `VrInitialized`, `DesktopMode`, `OscStartFailed`, `ShaderKeywordLimitExceeded`, `AudioConfigurationChanged`, `InputDeviceSet`, `Screenshot`, `ApiGetRequest`, `UdonException`

Lines no recognizer matches are still available through `LogLine::tag` and `LogLine::message`.

## Features

- `serde`: `Serialize` for events and instance transitions, and `Serialize` and `Deserialize` for `InstanceState`. `LogEvent` and `InstanceTransition` are tagged with a `type` field, such as `{"type":"PlayerJoined","displayName":"Example","userId":null}`.
- `tsify`: TypeScript declarations for the same types, for WebAssembly builds with `wasm-bindgen`. Enables `serde`.

The npm package [`vrchat-output-log`](https://www.npmjs.com/package/vrchat-output-log) is built from this crate with these features.

## License

Licensed under either of [Apache License, Version 2.0](https://github.com/Map1en/VRCX-0/blob/HEAD/crates/vrchat-output-log/LICENSE-APACHE) or [MIT license](https://github.com/Map1en/VRCX-0/blob/HEAD/crates/vrchat-output-log/LICENSE-MIT), at your option.
