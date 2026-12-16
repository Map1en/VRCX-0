use super::*;
use serde_json::json;
use std::path::PathBuf;

struct Fixture(PathBuf);

impl Fixture {
    fn new(name: &str, chunks: &[(&str, &str)]) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "backfill-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        image::RgbaImage::new(2, 2).save(&path).unwrap();
        let mut file = png::PngFile::open_rw(path.to_str().unwrap()).unwrap();
        for (key, text) in chunks {
            assert!(file
                .write_chunk(&png::generate_text_chunk(key, text))
                .unwrap());
        }
        Self(path)
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
        let _ = fs::remove_dir(self.0.parent().unwrap());
    }
}

const NAME: &str = "VRChat_2026-11-03_00-19-11.674_2160x3840.png";
const XML:&str = "<x:xmpmeta><Author>Original</Author><AuthorID>usr_original</AuthorID><DateTime>2026-11-03T00:19:12.1195845+08:00</DateTime><WorldID>wrld_a</WorldID><WorldDisplayName>Original world</WorldDisplayName></x:xmpmeta>";

fn metadata() -> Value {
    json!({"application":"VRCX-0","version":1,"author":{"id":"usr_selected","displayName":"Selected"},"world":{"id":"wrld_a","name":"History","instanceId":"wrld_a:123"},"players":[{"id":"usr_friend","displayName":"Friend"}]})
}

#[test]
fn xmp_survives_replacement_and_gallery_round_trip() {
    let Fixture(ref path) = Fixture::new(NAME, &[("XML:com.adobe.xmp", XML)]);
    let before = path.metadata().unwrap().modified().unwrap();
    #[cfg(any(windows, target_os = "macos"))]
    let created = {
        let created = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000);
        fs::File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_times(FileTimes::new().set_created(created))
            .unwrap();
        created
    };
    let candidate = Candidate::inspect(path).unwrap();
    assert_eq!(
        candidate.captured_at,
        screenshot_capture_time(Some("2026-11-02T16:19:12.119Z"), "").unwrap()
    );
    assert_eq!(candidate.author_id, "usr_original");
    candidate.write(path, metadata()).unwrap();
    assert_eq!(path.metadata().unwrap().modified().unwrap(), before);
    #[cfg(any(windows, target_os = "macos"))]
    assert_eq!(path.metadata().unwrap().created().unwrap(), created);
    let gallery = screenshot_metadata::get_screenshot_metadata(path.to_str().unwrap()).unwrap();
    assert_eq!(gallery.author.id, "usr_original");
    assert_eq!(gallery.world.name.as_deref(), Some("Original world"));
    assert_eq!(gallery.world.instance_id, "wrld_a:123");
    assert_eq!(gallery.players[0].id, "usr_friend");
    assert_eq!(
        serde_json::to_value(gallery).unwrap()["inferredFromHistory"],
        true
    );
    assert_eq!(Candidate::inspect(path), Err(Skip::HasPlayers));
}

#[test]
fn fills_absent_or_empty_lists_and_keeps_existing_fields() {
    for chunks in [
        vec![],
        vec![(
            "Description",
            r#"{"application":"VRCX-0","note":"keep","extra":7}"#,
        )],
        vec![(
            "Description",
            r#"{"application":"VRCX","players":[],"author":{"displayName":"Name"}}"#,
        )],
    ] {
        let Fixture(ref path) = Fixture::new(NAME, &chunks);
        let candidate = Candidate::inspect(path).unwrap();
        candidate.write(path, metadata()).unwrap();
        let texts = screenshot_metadata::read_text_metadata(path.to_str().unwrap());
        assert_eq!(texts.len(), 1);
        let saved: Value = serde_json::from_str(&texts[0]).unwrap();
        assert_eq!(saved["author"]["id"], "usr_selected");
        if candidate.original.get("extra").is_some() {
            assert_eq!(saved["extra"], 7);
            assert_eq!(saved["note"], "keep");
        }
        if candidate.original["author"]["displayName"] == "Name" {
            assert_eq!(saved["author"]["displayName"], "Name");
        }
    }
}

#[test]
fn invalid_or_changed_files_are_never_replaced() {
    let Fixture(ref path) = Fixture::new("holiday.png", &[]);
    assert_eq!(Candidate::inspect(path), Err(Skip::MissingTime));
    let Fixture(ref path) = Fixture::new(NAME, &[]);
    let candidate = Candidate::inspect(path).unwrap();
    assert!(screenshot_metadata::write_vrcx_metadata(
        "{broken",
        path.to_str().unwrap()
    ));
    let before = fs::read(path).unwrap();
    assert_eq!(Candidate::inspect(path), Err(Skip::Damaged));
    assert!(candidate.write(path, metadata()).is_err());
    assert_eq!(fs::read(path).unwrap(), before);
}

#[test]
fn legacy_xmp_author_survives_backfill_with_a_different_selected_account() {
    let xml = r#"<x:xmpmeta xmlns:xmp="http://ns.adobe.com/xap/1.0/"><xmp:CreatorTool>VRChat</xmp:CreatorTool><xmp:Author>usr_legacy</xmp:Author></x:xmpmeta>"#;
    let Fixture(ref path) = Fixture::new(NAME, &[("XML:com.adobe.xmp", xml)]);
    let name = path.to_str().unwrap();
    let gallery = || screenshot_metadata::get_screenshot_metadata(name).unwrap();
    assert_eq!(gallery().author.id, "usr_legacy");
    let candidate = Candidate::inspect(path).unwrap();
    assert_eq!(candidate.author_id, "usr_legacy");
    candidate.write(path, metadata()).unwrap();
    let saved = screenshot_metadata::read_text_metadata(name)
        .into_iter()
        .find_map(|text| serde_json::from_str::<Value>(&text).ok())
        .unwrap();
    assert_eq!(saved["author"]["id"], "usr_legacy");
    assert_ne!(saved["author"]["displayName"], "usr_legacy");
    assert_eq!(gallery().author.id, "usr_legacy");
}

#[test]
fn display_name_alone_does_not_select_an_account() {
    let xml = "<x:xmpmeta><Author>Photographer</Author><WorldID>wrld_a:456</WorldID></x:xmpmeta>";
    let Fixture(ref path) = Fixture::new(NAME, &[("XML:com.adobe.xmp", xml)]);
    let candidate = Candidate::inspect(path).unwrap();
    assert!(candidate.author_id.is_empty());
    assert_eq!(candidate.xmp_world_id, "wrld_a");
    candidate.write(path, metadata()).unwrap();
    let saved = screenshot_metadata::get_screenshot_metadata(path.to_str().unwrap()).unwrap();
    assert_eq!(saved.author.id, "usr_selected");
    assert_eq!(saved.author.display_name.as_deref(), Some("Photographer"));
    assert_eq!(saved.world.instance_id, "wrld_a:456");
}

#[test]
fn invalid_author_ids_do_not_override_the_selected_account() {
    let xml = "<x:xmpmeta><AuthorID>Photographer</AuthorID></x:xmpmeta>";
    let description = r#"{"application":"VRCX","author":{"id":"Name"}}"#;
    let Fixture(ref path) = Fixture::new(
        NAME,
        &[("XML:com.adobe.xmp", xml), ("Description", description)],
    );
    let candidate = Candidate::inspect(path).unwrap();
    assert!(candidate.author_id.is_empty());
    candidate.write(path, metadata()).unwrap();
    let saved = screenshot_metadata::get_screenshot_metadata(path.to_str().unwrap()).unwrap();
    assert_eq!(saved.author.id, "usr_selected");
}

#[test]
fn broken_xmp_or_corrupt_image_cannot_replace_the_original() {
    let Fixture(ref path) =
        Fixture::new(NAME, &[("XML:com.adobe.xmp", "<x:xmpmeta><Author>broken")]);
    assert_eq!(Candidate::inspect(path), Err(Skip::Damaged));
    let Fixture(ref path) = Fixture::new(NAME, &[]);
    let mut bytes = fs::read(path).unwrap();
    let offset = bytes.windows(4).position(|v| v == b"IDAT").unwrap();
    bytes[offset + 4] ^= 0xff;
    fs::write(path, &bytes).unwrap();
    assert!(Candidate::inspect(path)
        .unwrap()
        .write(path, metadata())
        .is_err());
    assert_eq!(fs::read(path).unwrap(), bytes);
}

#[test]
fn latin1_description_chunk_is_unsupported_not_damaged() {
    let Fixture(ref path) = Fixture::new(NAME, &[]);
    let mut data = b"Description\0".to_vec();
    data.extend_from_slice(br#"{"application":"VRCX","author":{},"world":{}}"#);
    let chunk = png::PngChunk {
        index: 0,
        chunk_type: png::ChunkType::Unknown,
        chunk_type_str: "tEXt".into(),
        data,
    };
    let mut file = png::PngFile::open_rw(path.to_str().unwrap()).unwrap();
    assert!(file.write_chunk(&chunk).unwrap());
    drop(file);
    assert_eq!(Candidate::inspect(path), Err(Skip::Unsupported));
}
