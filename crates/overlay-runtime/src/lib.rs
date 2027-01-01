mod avatar_cache;
mod config;
pub mod desktop_widget;
mod eligibility;
mod localization;
mod manager;

mod runtime;
mod service;
mod services;
mod startup_notice;
pub mod surfaces;
mod test_preview;
mod tracker_watch;

pub use eligibility::{VrOverlayEligibility, WristOverlayStartMode};
pub use manager::VrOverlayManager;
pub use runtime::{
    VrOverlayActivitySink, VrOverlayRuntime, VrOverlayRuntimeSnapshot,
    VR_OVERLAY_ENABLED_CONFIG_KEY,
};
pub use service::{
    HostVrOverlayService, OverlayBackendPreference, OverlayServiceStartError,
    OverlayServiceStartErrorReason, VrOverlayServiceControl,
};
pub use services::VrOverlayRuntimeServices;
pub use surfaces::wrist::{
    build_wrist_surface_model, WristOverlayFrameInput, WristOverlayRenderOptions,
    WristOverlaySizePreset, WristRuntimeFooter, WristRuntimeNowPlaying,
};
