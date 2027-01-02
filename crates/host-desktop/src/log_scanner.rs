use std::fs::{self, File};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

use chrono::{Local, NaiveDateTime};
use vrchat_output_log::{recognize, InstanceState, InstanceTransition, LogLine};
use vrcx_0_core::game_log_parser::{
    clean_location, convert_log_time_to_iso8601, LogLocationSnapshot,
};
use vrcx_0_core::vrchat_log_reader::parse_output_log_file_timestamp;

struct LogFileCandidate {
    path: PathBuf,
    file_name: String,
    timestamp: NaiveDateTime,
}

pub fn scan_current_location_snapshot(log_dir: &Path) -> Option<LogLocationSnapshot> {
    let candidate = latest_output_log_candidate(log_dir)?;
    scan_log_file_location_snapshot(&candidate.path, &candidate.file_name)
}

fn latest_output_log_candidate(log_dir: &Path) -> Option<LogFileCandidate> {
    if !log_dir.exists() {
        return None;
    }

    fs::read_dir(log_dir)
        .ok()?
        .filter_map(|entry| entry.ok())
        .filter_map(|entry| {
            let path = entry.path();
            if !path.is_file() {
                return None;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            Some(LogFileCandidate {
                path,
                timestamp: parse_output_log_file_timestamp(&name)?,
                file_name: name,
            })
        })
        .max_by_key(|candidate| candidate.timestamp)
}

fn scan_log_file_location_snapshot(path: &Path, file_name: &str) -> Option<LogLocationSnapshot> {
    let file = File::open(path).ok()?;
    let reader = BufReader::with_capacity(65536, file);
    let mut instance = InstanceState::default();
    let mut current_location: Option<LogLocationSnapshot> = None;
    let future_cutoff = Local::now().naive_local() + chrono::Duration::minutes(61);

    for line in reader.lines().map_while(Result::ok) {
        let trimmed = line.trim_end();
        let Some(log_line) = LogLine::parse(trimmed) else {
            continue;
        };
        if log_line.time > future_cutoff {
            continue;
        }
        let Some(event) = recognize(&log_line) else {
            continue;
        };

        match instance.observe(&event) {
            Some(InstanceTransition::Joined {
                location,
                world_name,
                ..
            }) => {
                let location = clean_location(&location);
                if !location.is_empty() {
                    current_location = Some(LogLocationSnapshot {
                        location,
                        world_name: world_name.unwrap_or_default(),
                        created_at: convert_log_time_to_iso8601(trimmed),
                        file_name: file_name.to_string(),
                    });
                }
            }
            Some(InstanceTransition::Left { .. }) => current_location = None,
            _ => {}
        }
    }

    current_location
}

#[cfg(test)]
mod tests;
