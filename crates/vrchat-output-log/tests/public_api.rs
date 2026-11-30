use vrchat_output_log::{
    chrono, recognize, recognize_continuation, InstanceState, InstanceTransition, LogEvent,
    LogLevel, LogLine, ResourceKind, VideoErrorSource,
};

const LOG: &str = "\
2026.01.02 03:04:00 Debug      -  [Behaviour] Entering Room: Example World
2026.01.02 03:04:01 Debug      -  [Behaviour] Joining wrld_example:1
2026.01.02 03:04:02 Debug      -  [Behaviour] OnPlayerJoined Example (usr_00000000-0000-4000-8000-000000000001)
2026.01.02 03:04:03 Debug      -  [Image Download] Attempting to load image from URL 'https://example.test/a.png'
2026.01.02 03:04:04 Error      -  [AVProVideo] Error: HTTP 403 Forbidden
2026.01.02 03:04:05 Error      -  [<color=#EF6291>WorldScript</color>] Something the crate does not know
VRC.Udon.VM.UdonVMException: outer ---> VRC.Udon.VM.UdonVMException: inner
2026.01.02 03:04:06 Debug      -  [Behaviour] Destination fetching: wrld_next:2
2026.01.02 03:04:07 Debug      -  [Behaviour] OnLeftRoom
2026.01.02 03:04:08 Debug      -  VRCApplication: OnApplicationQuit at 12.5";

#[derive(Debug, Default, PartialEq)]
struct Summary {
    levels: Vec<&'static str>,
    unknown_tags: Vec<String>,
    players: Vec<(String, Option<String>)>,
    images: Vec<String>,
    video_errors: Vec<String>,
    udon_errors: Vec<String>,
    transitions: Vec<String>,
    quit: bool,
}

fn summarize(log: &str, instance: &mut InstanceState) -> Summary {
    let mut summary = Summary::default();
    for raw in log.lines() {
        let event = match LogLine::parse(raw) {
            Some(line) => {
                summary.levels.push(match line.level {
                    LogLevel::Debug => "debug",
                    LogLevel::Error => "error",
                    _ => "other",
                });
                let event = recognize(&line);
                if event.is_none() {
                    summary
                        .unknown_tags
                        .extend(line.tag.map(|tag| format!("{tag}: {}", line.message)));
                }
                event
            }
            None => recognize_continuation(raw),
        };
        let Some(event) = event else { continue };

        match instance.observe(&event) {
            Some(InstanceTransition::Joined {
                location,
                world_name,
                ..
            }) => summary
                .transitions
                .push(format!("joined {location} in {world_name:?}")),
            Some(InstanceTransition::Left {
                traveling_to_location,
                ..
            }) => summary
                .transitions
                .push(format!("left for {traveling_to_location:?}")),
            _ => {}
        }

        match event {
            LogEvent::PlayerJoined {
                display_name,
                user_id,
                ..
            } => summary.players.push((display_name, user_id)),
            LogEvent::ResourceLoad {
                kind: ResourceKind::Image,
                url,
                ..
            } => summary.images.push(url),
            LogEvent::VideoError {
                source: VideoErrorSource::AvPro,
                message,
                ..
            } => summary.video_errors.push(message),
            LogEvent::UdonException { message, .. } => summary.udon_errors.push(message),
            LogEvent::ApplicationQuit => summary.quit = true,
            _ => {}
        }
    }
    summary
}

#[test]
fn downstream_code_reads_a_log_through_the_public_api() {
    let mut instance = InstanceState::default();
    instance.world_name = Some("Restored from a checkpoint".into());

    assert_eq!(
        summarize(LOG, &mut instance),
        Summary {
            levels: vec![
                "debug", "debug", "debug", "debug", "error", "error", "debug", "debug", "debug"
            ],
            unknown_tags: vec!["WorldScript: Something the crate does not know".into()],
            players: vec![(
                "Example".into(),
                Some("usr_00000000-0000-4000-8000-000000000001".into())
            )],
            images: vec!["https://example.test/a.png".into()],
            video_errors: vec!["HTTP 403 Forbidden".into()],
            udon_errors: vec!["inner".into()],
            transitions: vec![
                "joined wrld_example:1 in Some(\"Example World\")".into(),
                "left for Some(\"wrld_next:2\")".into(),
            ],
            quit: true,
        }
    );
    assert_eq!(instance, InstanceState::default());
    let first: chrono::NaiveDateTime = LogLine::parse(LOG.lines().next().unwrap()).unwrap().time;
    assert_eq!(first.to_string(), "2026-01-02 03:04:00");
    assert_eq!(LogLevel::Warning.as_str(), "Warning");
}
