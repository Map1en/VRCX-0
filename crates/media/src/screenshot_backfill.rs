use std::fs::{self, File, FileTimes};
use std::io::{self, Read, Seek, SeekFrom, Write};
#[cfg(target_os = "macos")]
use std::os::macos::fs::FileTimesExt;
#[cfg(windows)]
use std::os::windows::fs::FileTimesExt;
use std::path::Path;
use std::time::SystemTime;

use crate::{png, screenshot_metadata};
use serde_json::Value;
use vrcx_0_core::screenshots::{
    checked_vrc_image, parse_lfs_picture, screenshot_capture_time, ScreenshotMetadata,
};

#[derive(Debug, PartialEq)]
pub enum Skip {
    Unsupported,
    Damaged,
    HasPlayers,
    MissingTime,
}

#[derive(Debug, PartialEq)]
pub struct Candidate {
    pub captured_at: i64,
    pub author_id: String,
    pub xmp_world_id: String,
    modified: SystemTime,
    #[cfg(any(windows, target_os = "macos"))]
    created: Option<SystemTime>,
    size: u64,
    description: Option<(u64, u64)>,
    original: Value,
    xmp: Option<String>,
}

impl Candidate {
    pub fn inspect(path: &Path) -> Result<Self, Skip> {
        if !path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("png"))
        {
            return Err(Skip::Unsupported);
        }
        Self::read(path).map_err(|_| Skip::Damaged)?
    }

    fn read(path: &Path) -> io::Result<Result<Self, Skip>> {
        let stat = path.symlink_metadata()?;
        if !stat.is_file() {
            return Ok(Err(Skip::Unsupported));
        }
        let mut file = File::open(path)?;
        let mut signature = [0; 8];
        file.read_exact(&mut signature)?;
        if signature != *b"\x89PNG\r\n\x1a\n" {
            return Ok(Err(Skip::Unsupported));
        }
        let mut xmp = None;
        let mut description = None;
        let mut original = serde_json::json!({});
        let mut seen_data = false;
        loop {
            let start = file.stream_position()?;
            let mut header = [0; 8];
            file.read_exact(&mut header)?;
            let len = u32::from_be_bytes(header[..4].try_into().unwrap()) as u64;
            let kind = &header[4..];
            let end = start + len + 12;
            if end > stat.len() || (start == 8 && (kind != b"IHDR" || len != 13)) {
                return Ok(Err(Skip::Damaged));
            }
            if kind == b"IEND" {
                if !seen_data || len != 0 || end != stat.len() {
                    return Ok(Err(Skip::Damaged));
                }
                break;
            }
            seen_data |= kind == b"IDAT";
            if !matches!(kind, b"iTXt" | b"tEXt" | b"zTXt") {
                file.seek(SeekFrom::Start(end))?;
                continue;
            }
            if len > 16 * 1024 * 1024 {
                return Ok(Err(Skip::Unsupported));
            }
            let mut data = vec![0; len as usize];
            file.read_exact(&mut data)?;
            let mut crc = [0; 4];
            file.read_exact(&mut crc)?;
            if png::crc32(&data, png::crc32(kind, 0)) != u32::from_be_bytes(crc) {
                return Ok(Err(Skip::Damaged));
            }
            let key = data.split(|b| *b == 0).next().unwrap();
            if !matches!(key, b"Description" | b"XML:com.adobe.xmp") {
                continue;
            }
            if kind != b"iTXt" {
                return Ok(Err(Skip::Unsupported));
            }
            let Some(bytes) = data[key.len()..].strip_prefix(&[0; 5]) else {
                return Ok(Err(Skip::Damaged));
            };
            let Ok(text) = std::str::from_utf8(bytes) else {
                return Ok(Err(Skip::Damaged));
            };
            if key == b"XML:com.adobe.xmp" {
                if xmp.replace(text.to_owned()).is_some() {
                    return Ok(Err(Skip::Damaged));
                }
            } else {
                if description.replace((start, end)).is_some() {
                    return Ok(Err(Skip::Damaged));
                }
                if text.starts_with("lfs|") || text.starts_with("screenshotmanager|") {
                    let legacy = parse_lfs_picture(text);
                    if !legacy.players.is_empty() {
                        return Ok(Err(Skip::HasPlayers));
                    }
                    if legacy.version <= 0 || legacy.world.id.is_empty() {
                        return Ok(Err(Skip::Damaged));
                    }
                    original = serde_json::to_value(legacy)?;
                } else {
                    original = serde_json::from_str(text)?;
                    if !matches!(original["application"].as_str(), Some("VRCX" | "VRCX-0")) {
                        return Ok(Err(Skip::Damaged));
                    }
                }
            }
        }
        let native = match &xmp {
            Some(xml) => match checked_vrc_image(xml) {
                Some(value) => value,
                None => return Ok(Err(Skip::Damaged)),
            },
            None => ScreenshotMetadata::default(),
        };
        for field in ["author", "world"] {
            if original.get(field).is_none() {
                original[field] = serde_json::json!({});
            }
        }
        let saved: ScreenshotMetadata = serde_json::from_value(original.clone())?;
        let native_id = native.author.id;
        let saved_id = saved.author.id;
        if saved.error.is_some()
            || (native_id.starts_with("usr_")
                && saved_id.starts_with("usr_")
                && native_id != saved_id)
        {
            return Ok(Err(Skip::Damaged));
        }
        if !saved.players.is_empty() {
            return Ok(Err(Skip::HasPlayers));
        }
        let Some(captured_at) = screenshot_capture_time(
            native.timestamp.as_deref(),
            path.file_name()
                .and_then(|v| v.to_str())
                .unwrap_or_default(),
        ) else {
            return Ok(Err(Skip::MissingTime));
        };
        let author_id = [native_id, saved_id]
            .into_iter()
            .find(|id| id.starts_with("usr_"))
            .unwrap_or_default();
        original["author"]["id"] = author_id.clone().into();
        fill(
            &mut original["author"]["displayName"],
            native.author.display_name.into(),
        );
        let xmp_world_id = native
            .world
            .id
            .split(':')
            .next()
            .unwrap_or_default()
            .to_owned();
        if native.world.instance_id.contains(':') {
            fill(
                &mut original["world"]["instanceId"],
                native.world.instance_id.into(),
            );
        }
        fill(&mut original["world"]["id"], native.world.id.into());
        fill(&mut original["world"]["name"], native.world.name.into());
        Ok(Ok(Self {
            captured_at,
            author_id,
            xmp_world_id,
            modified: stat.modified()?,
            #[cfg(any(windows, target_os = "macos"))]
            created: stat.created().ok(),
            size: stat.len(),
            description,
            original,
            xmp,
        }))
    }

    pub fn write(&self, path: &Path, mut metadata: Value) -> io::Result<()> {
        if Self::inspect(path).as_ref() != Ok(self) {
            return Err(io::Error::other("screenshot changed"));
        }
        let mut merged = self.original.clone();
        for field in ["application", "version"] {
            fill(&mut merged[field], metadata[field].take());
        }
        for field in ["author", "world"] {
            let Value::Object(data) = metadata[field].take() else {
                return Err(io::Error::other("invalid history metadata"));
            };
            for (key, value) in data {
                fill(&mut merged[field][&key], value);
            }
        }
        merged["players"] = metadata["players"].take();
        merged["inferredFromHistory"] = true.into();
        let text = merged.to_string();
        let expected: ScreenshotMetadata = serde_json::from_value(merged)?;
        if expected.players.is_empty() {
            return Err(io::Error::other("empty roster"));
        }
        let temp = path.with_extension(format!("{}.backfill.tmp", std::process::id()));
        let mut output = File::create_new(&temp)?;
        let result = (|| {
            let mut input = File::open(path)?;
            let mut head = [0; 33];
            input.read_exact(&mut head)?;
            output.write_all(&head)?;
            let chunk = png::generate_text_chunk("Description", &text).to_bytes();
            output.write_all(&chunk)?;
            if let Some((start, end)) = self.description {
                io::copy(&mut (&mut input).take(start - 33), &mut output)?;
                input.seek(SeekFrom::Start(end))?;
            }
            io::copy(&mut input, &mut output)?;
            drop(input);
            output.sync_all()?;
            let name = temp
                .to_str()
                .ok_or_else(|| io::Error::other("invalid path"))?;
            let texts = screenshot_metadata::read_text_metadata(name);
            if !texts.contains(&text)
                || self.xmp.as_ref().is_some_and(|xml| !texts.contains(xml))
                || !screenshot_metadata::can_decode_image(&temp)
            {
                return Err(io::Error::other("screenshot verification failed"));
            }
            output.set_times(self.times())?;
            drop(output);
            if Self::inspect(path).as_ref() != Ok(self) {
                return Err(io::Error::other("screenshot changed"));
            }
            fs::rename(&temp, path)
        })();
        if result.is_err() {
            let _ = fs::remove_file(temp);
        }
        result
    }
}

impl Candidate {
    fn times(&self) -> FileTimes {
        let times = FileTimes::new().set_modified(self.modified);
        #[cfg(any(windows, target_os = "macos"))]
        if let Some(created) = self.created {
            return times.set_created(created);
        }
        times
    }
}

fn fill(target: &mut Value, value: Value) {
    if target.is_null() || target.as_str() == Some("") {
        *target = value;
    }
}

#[cfg(test)]
mod tests;
