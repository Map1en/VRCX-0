use std::fmt::Write as _;
use std::path::Path;

use vrchat_output_log::{recognize, recognize_continuation, InstanceState, LogLine};

fn describe(log: &str) -> String {
    let mut instance = InstanceState::default();
    let mut out = String::new();
    for (index, raw) in log.lines().enumerate() {
        let event = match LogLine::parse(raw) {
            Some(line) => recognize(&line),
            None => recognize_continuation(raw),
        };
        let Some(event) = event else { continue };
        writeln!(out, "{}: {event:?}", index + 1).unwrap();
        if let Some(transition) = instance.observe(&event) {
            writeln!(out, "{}: -> {transition:?}", index + 1).unwrap();
        }
    }
    out
}

#[test]
fn redacted_real_logs_match_their_snapshots() {
    let corpus = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus");
    let update = std::env::var_os("UPDATE_CORPUS").is_some();
    let mut logs: Vec<_> = std::fs::read_dir(&corpus)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "txt"))
        .collect();
    logs.sort();
    assert!(!logs.is_empty());
    for log in logs {
        let actual = describe(&std::fs::read_to_string(&log).unwrap());
        let expected_path = log.with_extension("expected");
        if update {
            std::fs::write(&expected_path, &actual).unwrap();
            continue;
        }
        let expected = std::fs::read_to_string(&expected_path).unwrap_or_default();
        assert_eq!(
            actual,
            expected,
            "{} changed; rerun with UPDATE_CORPUS=1 after checking the difference",
            log.display()
        );
    }
}
