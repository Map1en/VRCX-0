# vrchat-output-log

Recognizes events in VRChat `output_log_*.txt` files. Built from the Rust crate [`vrchat-output-log`](https://crates.io/crates/vrchat-output-log) with WebAssembly, so both recognize the same lines.

The recognizers cover lines written by the VRChat client and the components it ships with. There are no recognizers for lines printed by worlds, world prefabs or other third-party scripts.

The package only reports what the log says; the log does not record a time zone. Finding and watching log files, removing duplicates, filtering, turning events into messages and storing them are left to the caller.

**Status:** early. While the version is below 1.0, minor versions may change the API.

## Installation

```sh
npm install vrchat-output-log
```

## Usage

```js
import { readFileSync } from 'node:fs';

import { LogReader } from 'vrchat-output-log';

const reader = new LogReader();
for (const raw of readFileSync(path, 'utf8').split('\n')) {
    const { line, event, transition } = reader.read(raw);
    if (transition?.type === 'Joined') {
        console.log(`joined ${transition.location} (${transition.worldName})`);
    }
    if (event?.type === 'PlayerJoined') {
        console.log(`${event.displayName} joined at ${line?.time}`);
    }
}
```

Feed every line to one reader in log order. `read` returns:

- `line`: the header fields (`time`, `level`, `tag`, `message`, `content`), or `undefined` when the line continues the previous one. Continuation lines carry no time of their own.
- `event`: the recognized event, or `undefined`. Each event has a `type` field; TypeScript narrows the other fields on it.
- `transition`: `Joined` or `Left` when the event completes an instance change, joining the world name and the destination from earlier lines.

`time` looks like `2026-01-02T03:04:05`. The log does not record a time zone.

To continue reading a file later, save `reader.state` and pass it to `new LogReader(state)`.

The format changes between client builds without notice. Treat every event as what the log says, not as a verified fact: worlds can write arbitrary lines into the same file. New event types and fields can appear in any release, so keep a default branch when switching on `type`.

## Events

Event names use VRChat API terms, such as instance and location, even where the log says "room".

- **Instances:** `InstanceEntering`, `InstanceJoining`, `InstanceLeft`, `Traveling`, `InstanceJoinFailed`, `InstanceJoinBlocked`, `InstanceResetScheduled`, `PortalSpawned`
- **Users:** `Authenticated`, `PlayerJoined`, `PlayerLeft`, `AvatarSwitching`, `AvatarPedestalSwitch`
- **Notifications:** `NotificationReceived`
- **Moderation:** `VoteKickInitiated`, `VoteKickSucceeded`, `ExecutiveMessage`
- **Inventory:** `StickerSpawned`
- **Video players:** `VideoUrlResolving`, `VideoError`
- **String and image downloads:** `ResourceLoad`
- **Client:** `ApplicationQuit`, `VrInitialized`, `DesktopMode`, `OscStartFailed`, `ShaderKeywordLimitExceeded`, `AudioConfigurationChanged`, `InputDeviceSet`, `Screenshot`, `ApiGetRequest`, `UdonException`

Lines no recognizer matches are still available through `line.tag` and `line.message`.

## License

Licensed under either of [Apache License, Version 2.0](https://github.com/Map1en/VRCX-0/blob/HEAD/crates/vrchat-output-log/LICENSE-APACHE) or [MIT license](https://github.com/Map1en/VRCX-0/blob/HEAD/crates/vrchat-output-log/LICENSE-MIT), at your option.
