use super::*;
use proptest::prelude::*;

fn exercise(raw: &str, instance: &mut InstanceState) {
    let _ = recognize_continuation(raw);
    if let Some(line) = LogLine::parse(raw) {
        assert!(line.content.ends_with(line.message));
        if let Some(event) = recognize(&line) {
            let _ = instance.observe(&event);
        }
    }
}

fn level() -> impl Strategy<Value = String> {
    prop_oneof![
        Just("Debug".to_string()),
        Just("Warning".to_string()),
        Just("Error".to_string()),
        Just("Log".to_string()),
        "\\PC{0,10}",
    ]
}

fn noise() -> impl Strategy<Value = String> {
    prop_oneof![
        any::<String>(),
        "\\PC{0,40}",
        "[ '()<>,:_~\\-]{0,12}",
        "[\u{FFFD}\u{200B}\u{200D}\u{202E}\u{301}中é🎵Ã¤]{0,8}",
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2048))]

    #[test]
    fn arbitrary_raw_lines_never_panic(raw in any::<String>()) {
        exercise(&raw, &mut InstanceState::default());
    }

    #[test]
    fn arbitrary_content_after_a_valid_header_never_panics(
        level in level(),
        content in any::<String>(),
    ) {
        let raw = format!("2026.01.02 03:04:05 {level:<10} -  {content}");
        exercise(&raw, &mut InstanceState::default());
    }

    #[test]
    fn anchors_mixed_with_noise_never_panic(
        anchor in prop::sample::select(ANCHORS),
        second in prop::sample::select(ANCHORS),
        before in noise(),
        middle in noise(),
        after in noise(),
        world_name in any::<String>(),
        traveling_to_location in any::<String>(),
    ) {
        let mut instance = InstanceState {
            world_name: Some(world_name),
            traveling_to_location: Some(traveling_to_location),
        };
        for content in [
            format!("{anchor}{middle}"),
            format!("{before}{anchor}{middle}{second}{after}"),
            format!("{anchor}{second}{middle}"),
        ] {
            let raw = format!("2026.01.02 03:04:05 Debug      -  {content}");
            exercise(&raw, &mut instance);
        }
    }

    #[test]
    fn lossy_decoded_bytes_never_panic(bytes in prop::collection::vec(any::<u8>(), 0..200)) {
        let raw = String::from_utf8_lossy(&bytes).into_owned();
        exercise(&raw, &mut InstanceState::default());
        let with_header = format!("2026.01.02 03:04:05 Debug      -  {raw}");
        exercise(&with_header, &mut InstanceState::default());
    }
}

const GARBAGE: &[&str] = &[
    "",
    " ",
    "'",
    "''",
    "(",
    ")",
    " (",
    ") '",
    ") '中",
    "] ",
    ">",
    "> received at ",
    " to avatar ",
    "to avatar ",
    " added URL ",
    " spawned sticker inv_",
    "inv_",
    "中",
    "中文",
    "é",
    "e\u{301}",
    "🎵",
    "👩\u{200D}👩\u{200D}👧",
    "\u{FFFD}",
    "\u{FFFD}\u{FFFD}'",
    "\u{200B}",
    "\u{202E}abc",
    "\u{0}",
    "\t\r",
    "Ã¤Ã¶Ã¼",
    "ÎÍÎÏÏÌÍÌÏÏÍÏÎ",
    "æ–‡å\u{AD}—åŒ–ã'",
];

#[test]
fn every_anchor_survives_garbled_or_truncated_suffixes() {
    let mut instance = InstanceState::default();
    for anchor in ANCHORS {
        for left in GARBAGE {
            for right in GARBAGE {
                for content in [
                    format!("{anchor}{left}{right}"),
                    format!("{left}{anchor}{right}"),
                    format!("[Behaviour] {anchor}{left}"),
                ] {
                    let raw = debug(&content);
                    let _ = recognize_continuation(&raw);
                    if let Some(parsed) = LogLine::parse(&raw) {
                        if let Some(event) = recognize(&parsed) {
                            let _ = instance.observe(&event);
                        }
                    }
                }
            }
        }
    }
}
