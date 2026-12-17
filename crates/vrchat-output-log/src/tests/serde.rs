use serde_json::json;

use super::{event, expect, USER_ID};
use crate::{InstanceState, InstanceTransition, LogEvent};

#[test]
fn events_serialize_with_a_type_tag_and_camel_case_fields() {
    let joined = event(&format!("[Behaviour] OnPlayerJoined Example ({USER_ID})"));
    assert_eq!(
        serde_json::to_value(joined).unwrap(),
        json!({ "type": "PlayerJoined", "displayName": "Example", "userId": USER_ID })
    );
    assert_eq!(
        serde_json::to_value(LogEvent::InstanceLeft).unwrap(),
        json!({ "type": "InstanceLeft" })
    );
    let video = event("[Video Playback] ERROR: Video not found");
    assert_eq!(
        serde_json::to_value(video).unwrap(),
        json!({ "type": "VideoError", "source": "VideoPlayback", "message": "Video not found" })
    );
}

#[test]
fn instance_state_round_trips_and_transitions_serialize_tagged() {
    let mut state = InstanceState::default();
    state.observe(&expect("[Behaviour] Entering Room: Example World"));
    let saved = serde_json::to_value(&state).unwrap();
    assert_eq!(
        saved,
        json!({ "worldName": "Example World", "travelingToLocation": null })
    );
    assert_eq!(
        serde_json::from_value::<InstanceState>(saved).unwrap(),
        state
    );
    assert_eq!(
        serde_json::from_value::<InstanceState>(json!({})).unwrap(),
        InstanceState::default()
    );

    let mut restored: InstanceState =
        serde_json::from_value(json!({ "worldName": "Example World" })).unwrap();
    let transition = restored.observe(&expect("[Behaviour] OnLeftRoom"));
    assert_eq!(
        transition,
        Some(InstanceTransition::Left {
            traveling_to_location: None
        })
    );
    assert_eq!(
        serde_json::to_value(transition).unwrap(),
        json!({ "type": "Left", "travelingToLocation": null })
    );
}
