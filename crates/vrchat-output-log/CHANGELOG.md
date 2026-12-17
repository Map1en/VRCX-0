# Changelog

Changes that users of the crate can see. While the version is below 1.0, a breaking change raises the minor version and any other change raises the patch version.

## 0.1.2 - 2026-12-18

### Added

- Optional `serde` feature: `LogEvent`, `VideoErrorSource`, `ResourceKind` and `InstanceTransition` implement `Serialize`, and `InstanceState` implements `Serialize` and `Deserialize`. `LogEvent` and `InstanceTransition` are tagged with a `type` field, `VideoErrorSource` and `ResourceKind` serialize as strings, and field names are camelCase.
- Optional `tsify` feature: the same types derive `tsify::Tsify` for TypeScript declarations in WebAssembly builds.

## 0.1.1 - 2026-12-17

### Changed

- `LogEvent::DesktopMode` is now also reported for lines that start with `Initializing XR Failed.`.

### Fixed

- The license links in the README now work on docs.rs.

## 0.1.0 - 2026-11-30

Initial release.
