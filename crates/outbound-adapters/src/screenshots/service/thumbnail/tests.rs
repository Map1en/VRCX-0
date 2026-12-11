use std::collections::HashSet;
use std::sync::Arc;

use super::super::directories::ScreenshotDirectories;
use super::super::export::write_screenshots_zip;
use super::super::favorites::{LocalScreenshotFavoriteStore, LocalScreenshotLibraryAdapter};
use super::super::library::{
    forget_screenshot_file, scan_screenshot_library_in, start_screenshot_library_scan,
};
use super::super::paths::unix_time_millis;
use super::super::{is_managed_screenshot_file_path, is_screenshot_library_file_path};
use super::*;
use vrcx_0_application::media::ScreenshotFavorites;
use vrcx_0_application_core::{MemoryConfigStore, RuntimeEventBus, TaskSupervisor};
use vrcx_0_core::screenshots::plan_screenshot_zip_entries;

struct TestDir {
    path: PathBuf,
}

impl TestDir {
    fn new(name: &str) -> Self {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path =
            std::env::temp_dir().join(format!("vrcx-0-{name}-{}-{nonce}", std::process::id()));
        std::fs::create_dir_all(&path).unwrap();
        Self { path }
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

fn write_test_png(path: &Path) -> Result<()> {
    write_test_png_with_size(path, 2, 2)
}

fn write_test_png_with_size(path: &Path, width: u32, height: u32) -> Result<()> {
    let img = image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(
        width,
        height,
        image::Rgba([12, 34, 56, 255]),
    ));
    let mut buf = Vec::new();
    let encoder = image::codecs::png::PngEncoder::new(&mut buf);
    img.write_with_encoder(encoder)
        .map_err(|e| Error::Custom(format!("png encode: {e}")))?;
    std::fs::write(path, buf)?;
    Ok(())
}

fn write_text_chunk(path: &Path, keyword: &str, text: &str) -> Result<()> {
    let path_str = path.to_string_lossy();
    let mut png =
        png::PngFile::open_rw(&path_str).map_err(|e| Error::Custom(format!("png open: {e}")))?;
    let chunk = png::generate_text_chunk(keyword, text);
    assert!(png.write_chunk(&chunk)?);
    Ok(())
}

#[test]
fn screenshot_library_scan_emits_started_and_terminal_status_events() -> Result<()> {
    let dir = TestDir::new("screenshot-library-status-events");
    let root = dir.path.join("photos");
    std::fs::create_dir_all(&root)?;
    write_test_png(&root.join("one.png"))?;
    let cache = MetadataCacheDb::new(&dir.path.join("metadataCache.db"))?;
    let event_bus = RuntimeEventBus::new();
    let tasks = TaskSupervisor::new();

    let favorites = ScreenshotFavorites::new(
        std::sync::Arc::new(LocalScreenshotFavoriteStore::new(std::sync::Arc::new(
            vrcx_0_persistence::DatabaseService::new(&dir.path.join("VRCX-0.sqlite3"))?,
        ))),
        std::sync::Arc::new(LocalScreenshotLibraryAdapter::new(
            cache.clone(),
            dir.path.join("thumbnails"),
        )),
    );

    let started = start_screenshot_library_scan(
        &cache,
        favorites,
        dir.path.join("thumbnails"),
        event_bus.clone(),
        tasks.clone(),
        false,
        ScreenshotDirectories::new(path_string(&root), Arc::new(MemoryConfigStore::default()))?,
    );

    assert!(started.running);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while cache.scan_status().running && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let mut events = Vec::new();
    while events.len() < 2 && std::time::Instant::now() < deadline {
        events.extend(event_bus.take_events_for_test());
        if events.len() >= 2 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    tasks.stop_all();

    assert_eq!(events.len(), 2);
    assert!(events
        .iter()
        .all(|event| event.name == "screenshotLibraryScanStatus"));
    assert_eq!(events[0].payload["running"], serde_json::json!(true));
    assert_eq!(events[1].payload["running"], serde_json::json!(false));
    assert_eq!(events[1].payload["scanned"], serde_json::json!(1));
    Ok(())
}

#[test]
fn get_screenshot_metadata_reads_legacy_lfs_world_and_players_from_png() -> Result<()> {
    let dir = TestDir::new("screenshot-legacy-lfs");
    let path = dir.path.join("legacy.png");
    write_test_png(&path)?;
    write_text_chunk(
        &path,
        "Description",
        "lfs|2|author:usr_author,Ava|world:wrld_legacy,12345,Legacy World|pos:1.5,2.5,3.5|players:usr_one,1,2,3,Player One;usr_two,4.5,5.5,6.5,Player Two",
    )?;

    let path_str = path.to_string_lossy();
    let metadata = get_screenshot_metadata(&path_str).expect("metadata");

    assert_eq!(metadata.application.as_deref(), Some("lfs"));
    assert_eq!(metadata.world.id, "wrld_legacy");
    assert_eq!(metadata.world.name.as_deref(), Some("Legacy World"));
    assert_eq!(metadata.world.instance_id, "wrld_legacy:12345");
    assert_eq!(metadata.players.len(), 2);
    assert_eq!(metadata.players[0].id, "usr_one");
    assert_eq!(metadata.players[0].display_name, "Player One");
    assert_eq!(metadata.players[0].pos, Some([1.0, 2.0, 3.0]));
    assert_eq!(metadata.players[1].id, "usr_two");
    assert_eq!(metadata.players[1].display_name, "Player Two");
    assert_eq!(metadata.players[1].pos, Some([4.5, 5.5, 6.5]));
    Ok(())
}

#[test]
fn add_screenshot_metadata_writes_vrcx_world_and_players_for_new_screenshot() -> Result<()> {
    let dir = TestDir::new("screenshot-vrcx-metadata");
    let path = dir
        .path
        .join("VRChat_2026-05-08_00-00-00.000_3840x2160.png");
    write_test_png(&path)?;
    let path_str = path.to_string_lossy().into_owned();
    let metadata_json = serde_json::json!({
        "application": "VRCX-0",
        "version": 1,
        "author": {
            "id": "usr_author",
            "displayName": "Ava"
        },
        "world": {
            "id": "wrld_new",
            "name": "New Screenshot World",
            "instanceId": "wrld_new:98765~region(us)"
        },
        "players": [
            {
                "id": "usr_friend",
                "displayName": "Friend One"
            }
        ]
    })
    .to_string();

    let written_path = add_screenshot_metadata(&path_str, &metadata_json, "wrld_new", false);
    let metadata = get_screenshot_metadata(&path_str).expect("metadata");

    assert_eq!(written_path, path_str);
    assert!(has_vrcx_metadata(&path_str));
    assert_eq!(metadata.application.as_deref(), Some("VRCX-0"));
    assert_eq!(metadata.world.id, "wrld_new");
    assert_eq!(metadata.world.name.as_deref(), Some("New Screenshot World"));
    assert_eq!(metadata.world.instance_id, "wrld_new:98765~region(us)");
    assert_eq!(metadata.players.len(), 1);
    assert_eq!(metadata.players[0].id, "usr_friend");
    assert_eq!(metadata.players[0].display_name, "Friend One");
    Ok(())
}

#[test]
fn get_screenshot_metadata_merges_vrchat_world_name_with_vrcx_players() -> Result<()> {
    let dir = TestDir::new("screenshot-vrchat-vrcx-merge");
    let path = dir
        .path
        .join("VRChat_2026-05-08_00-00-01.000_3840x2160.png");
    write_test_png(&path)?;
    write_text_chunk(
        &path,
        "XML:com.adobe.xmp",
        r#"<x:xmpmeta xmlns:x="adobe:ns:meta/"><CreatorTool>VRChat</CreatorTool><Author>VRChat User</Author><AuthorID>usr_author</AuthorID><DateTime>2026-05-08T00:00:01.000Z</DateTime><WorldID>wrld_current</WorldID><WorldDisplayName>Current World Friends</WorldDisplayName></x:xmpmeta>"#,
    )?;
    let path_str = path.to_string_lossy().into_owned();
    let metadata_json = serde_json::json!({
        "application": "VRCX-0",
        "version": 1,
        "author": {
            "id": "usr_author",
            "displayName": "Ava"
        },
        "world": {
            "id": "wrld_current",
            "name": "JSON World",
            "instanceId": "wrld_current:12345~hidden(usr_hidden)~region(us)"
        },
        "players": [
            {
                "id": "usr_one",
                "displayName": "Player One"
            },
            {
                "id": "usr_two",
                "displayName": "Player Two"
            }
        ]
    })
    .to_string();

    assert_eq!(
        add_screenshot_metadata(&path_str, &metadata_json, "wrld_current", false),
        path_str
    );
    let metadata = get_screenshot_metadata(&path_str).expect("metadata");

    assert_eq!(metadata.application.as_deref(), Some("VRChat"));
    assert_eq!(metadata.author.id, "usr_author");
    assert_eq!(metadata.author.display_name.as_deref(), Some("VRChat User"));
    assert_eq!(
        metadata.timestamp.as_deref(),
        Some("2026-05-08T00:00:01.000Z")
    );
    assert_eq!(metadata.world.id, "wrld_current");
    assert_eq!(
        metadata.world.name.as_deref(),
        Some("Current World Friends")
    );
    assert_eq!(
        metadata.world.instance_id,
        "wrld_current:12345~hidden(usr_hidden)~region(us)"
    );
    assert_eq!(
        metadata
            .players
            .iter()
            .map(|player| player.display_name.as_str())
            .collect::<Vec<_>>(),
        vec!["Player One", "Player Two"]
    );
    Ok(())
}

#[test]
fn screenshot_library_scan_indexes_skips_and_deletes_png_files() -> Result<()> {
    let dir = TestDir::new("screenshot-library");
    let photos_dir = dir.path.join("photos");
    let nested_dir = photos_dir.join("nested");
    std::fs::create_dir_all(&nested_dir)?;
    let db_path = dir.path.join("metadataCache.db");
    let cache = MetadataCacheDb::new(&db_path)?;
    let image_path = nested_dir.join("VRChat_2026-05-08_00-00-02.000_3840x2160.png");
    write_test_png(&image_path)?;
    let metadata_json = serde_json::json!({
        "application": "VRCX-0",
        "version": 1,
        "author": {
            "id": "usr_author",
            "displayName": "Ava"
        },
        "world": {
            "id": "wrld_library",
            "name": "Library World",
            "instanceId": "wrld_library:12345"
        },
        "players": [],
        "timestamp": "2026-05-08T00:00:02.000Z"
    })
    .to_string();
    write_text_chunk(&image_path, "Description", &metadata_json)?;

    let thumb_dir = dir.path.join("thumbs");
    let first_status = scan_screenshot_library_in(
        &photos_dir,
        &cache,
        Some(&thumb_dir),
        false,
        None,
        false,
        None,
    );
    assert_eq!(first_status.scanned, 1);
    assert_eq!(first_status.indexed, 1);
    assert_eq!(first_status.changed, 1);
    assert_eq!(first_status.skipped, 0);
    assert_eq!(first_status.deleted, 0);
    assert_eq!(first_status.error, None);

    let folder_images = cache.list_screenshot_folder_images_for_root(
        &photos_dir.to_string_lossy(),
        &nested_dir.to_string_lossy(),
    )?;
    assert_eq!(folder_images.len(), 1);
    assert_eq!(
        folder_images[0].path,
        image_path.to_string_lossy().into_owned()
    );
    assert_eq!(folder_images[0].world_id.as_deref(), Some("wrld_library"));
    assert_eq!(
        folder_images[0].world_name.as_deref(),
        Some("Library World")
    );
    assert_eq!(folder_images[0].width, Some(2));
    assert_eq!(folder_images[0].height, Some(2));

    let world_images = cache.list_world_screenshots_for_roots(
        &[photos_dir.to_string_lossy().to_string()],
        "wrld_library",
    )?;
    assert_eq!(world_images.len(), 1);
    assert_eq!(
        world_images[0].path,
        image_path.to_string_lossy().into_owned()
    );

    let image_path_string = image_path.to_string_lossy().into_owned();
    let thumb_path =
        ensure_screenshot_thumbnail_in_root(&image_path_string, &thumb_dir, &cache, &photos_dir)?;
    assert!(Path::new(&thumb_path).is_file());

    let second_status = scan_screenshot_library_in(
        &photos_dir,
        &cache,
        Some(&thumb_dir),
        false,
        None,
        false,
        None,
    );
    assert_eq!(second_status.scanned, 1);
    assert_eq!(second_status.indexed, 0);
    assert_eq!(second_status.changed, 0);
    assert_eq!(second_status.skipped, 1);
    assert_eq!(second_status.deleted, 0);

    std::fs::remove_file(&image_path)?;
    let third_status = scan_screenshot_library_in(
        &photos_dir,
        &cache,
        Some(&thumb_dir),
        false,
        None,
        false,
        None,
    );
    assert_eq!(third_status.scanned, 0);
    assert_eq!(third_status.deleted, 1);
    assert!(cache
        .list_screenshot_folder_images_for_root(
            &photos_dir.to_string_lossy(),
            &nested_dir.to_string_lossy()
        )?
        .is_empty());
    assert!(cache
        .list_world_screenshots_for_roots(
            &[photos_dir.to_string_lossy().to_string()],
            "wrld_library"
        )?
        .is_empty());
    assert!(!Path::new(&thumb_path).exists());
    Ok(())
}

#[test]
fn screenshot_library_scan_repairs_stale_rows_without_metadata() -> Result<()> {
    let dir = TestDir::new("screenshot-library-stale-metadata");
    let photos_dir = dir.path.join("photos");
    std::fs::create_dir_all(&photos_dir)?;
    let db_path = dir.path.join("metadataCache.db");
    let cache = MetadataCacheDb::new(&db_path)?;
    let image_path = photos_dir.join("VRChat_2026-05-08_00-00-06.000_3840x2160.png");
    write_test_png(&image_path)?;
    let metadata_json = serde_json::json!({
        "application": "VRCX-0",
        "version": 1,
        "author": {
            "id": "usr_author",
            "displayName": "Ava"
        },
        "world": {
            "id": "wrld_repaired",
            "name": "Repaired World",
            "instanceId": "wrld_repaired:12345"
        },
        "players": []
    })
    .to_string();
    write_text_chunk(&image_path, "Description", &metadata_json)?;

    let file_metadata = std::fs::metadata(&image_path)?;
    let modified_at = file_metadata
        .modified()
        .map(unix_time_millis)
        .unwrap_or_default();
    let image_path_string = image_path.to_string_lossy().into_owned();
    cache.replace_library_entries(
        &photos_dir.to_string_lossy(),
        &HashSet::from([image_path_string.clone()]),
        &[ScreenshotLibraryEntry {
            scan_root: photos_dir.to_string_lossy().into_owned(),
            path: image_path_string.clone(),
            folder_path: photos_dir.to_string_lossy().into_owned(),
            file_name: "VRChat_2026-05-08_00-00-06.000_3840x2160.png".into(),
            size_bytes: file_metadata.len() as i64,
            modified_at,
            created_at: None,
            width: None,
            height: None,
            world_id: None,
            world_name: None,
            captured_at: None,
            captured_at_ms: modified_at,
            metadata_json: None,
            error: None,
        }],
        false,
    )?;
    cache.mark_library_entry_stale_for_test(&image_path_string)?;

    let status = scan_screenshot_library_in(&photos_dir, &cache, None, false, None, false, None);
    assert_eq!(status.scanned, 1);
    assert_eq!(status.indexed, 1);
    assert_eq!(status.changed, 1);
    assert_eq!(status.skipped, 0);

    let folder_images = cache.list_screenshot_folder_images_for_root(
        &photos_dir.to_string_lossy(),
        &photos_dir.to_string_lossy(),
    )?;
    assert_eq!(folder_images.len(), 1);
    assert_eq!(
        folder_images[0].world_name.as_deref(),
        Some("Repaired World")
    );
    Ok(())
}

#[test]
fn screenshot_library_queries_are_scoped_to_scan_root() -> Result<()> {
    let dir = TestDir::new("screenshot-library-root-scope");
    let root_a = dir.path.join("root-a");
    let root_b = dir.path.join("root-b");
    std::fs::create_dir_all(&root_a)?;
    std::fs::create_dir_all(&root_b)?;
    let cache = MetadataCacheDb::new(&dir.path.join("metadataCache.db"))?;
    let image_path = root_a.join("VRChat_2026-05-08_00-00-03.000_3840x2160.png");
    write_test_png(&image_path)?;
    let metadata_json = serde_json::json!({
        "application": "VRCX-0",
        "version": 1,
        "author": {
            "id": "usr_author",
            "displayName": "Ava"
        },
        "world": {
            "id": "wrld_scoped",
            "name": "Scoped World",
            "instanceId": "wrld_scoped:12345"
        },
        "players": []
    })
    .to_string();
    write_text_chunk(&image_path, "Description", &metadata_json)?;

    let status_a = scan_screenshot_library_in(&root_a, &cache, None, false, None, false, None);
    assert_eq!(status_a.indexed, 1);
    let status_b = scan_screenshot_library_in(&root_b, &cache, None, false, None, false, None);
    assert_eq!(status_b.scanned, 0);

    assert_eq!(
        cache
            .list_world_screenshots_for_roots(
                &[root_a.to_string_lossy().to_string()],
                "wrld_scoped"
            )?
            .len(),
        1
    );
    assert!(cache
        .list_world_screenshots_for_roots(&[root_b.to_string_lossy().to_string()], "wrld_scoped")?
        .is_empty());
    assert!(cache
        .screenshot_folder_tree_for_root(&root_b.to_string_lossy())?
        .folders
        .iter()
        .all(|folder| folder.total_image_count == 0));
    Ok(())
}

#[test]
fn ensure_screenshot_thumbnail_generates_and_reuses_webp_cache() -> Result<()> {
    let dir = TestDir::new("screenshot-thumbnail-cache");
    let cache = MetadataCacheDb::new(&dir.path.join("metadataCache.db"))?;
    let source_path = dir
        .path
        .join("VRChat_2026-05-08_00-00-04.000_3840x2160.png");
    let thumb_dir = dir.path.join("thumbs");
    write_test_png_with_size(&source_path, 64, 32)?;
    let source_path_string = source_path.to_string_lossy().into_owned();

    let first_thumb =
        ensure_screenshot_thumbnail_in_root(&source_path_string, &thumb_dir, &cache, &dir.path)?;
    assert!(Path::new(&first_thumb).is_file());
    assert!(first_thumb.ends_with(".webp"));
    let entries = cache.thumbnail_cache_entries();
    assert_eq!(entries.len(), 1);
    assert!(!Path::new(&entries[0].thumb_path).is_absolute());
    let first_modified_at = std::fs::metadata(&first_thumb)?.modified()?;

    let second_thumb =
        ensure_screenshot_thumbnail_in_root(&source_path_string, &thumb_dir, &cache, &dir.path)?;
    assert_eq!(first_thumb, second_thumb);
    assert_eq!(
        std::fs::metadata(&second_thumb)?.modified()?,
        first_modified_at
    );

    write_test_png_with_size(&source_path, 65, 32)?;
    let third_thumb =
        ensure_screenshot_thumbnail_in_root(&source_path_string, &thumb_dir, &cache, &dir.path)?;
    assert!(Path::new(&third_thumb).is_file());
    assert_ne!(first_thumb, third_thumb);
    assert!(!Path::new(&first_thumb).exists());
    Ok(())
}

#[test]
fn ensure_screenshot_thumbnail_rejects_sources_outside_root() -> Result<()> {
    let dir = TestDir::new("screenshot-thumbnail-root");
    let cache = MetadataCacheDb::new(&dir.path.join("metadataCache.db"))?;
    let source_root = dir.path.join("photos");
    let outside_root = dir.path.join("outside");
    let thumb_dir = dir.path.join("thumbs");
    std::fs::create_dir_all(&source_root)?;
    std::fs::create_dir_all(&outside_root)?;
    let outside_path = outside_root.join("VRChat_2026-05-08_00-00-05.000_3840x2160.png");
    write_test_png(&outside_path)?;

    let result = ensure_screenshot_thumbnail_in_root(
        &outside_path.to_string_lossy(),
        &thumb_dir,
        &cache,
        &source_root,
    );
    assert!(result.is_err());
    assert!(!thumb_dir.exists());
    Ok(())
}

#[test]
fn is_path_inside_directory_rejects_sibling_paths() -> Result<()> {
    let dir = TestDir::new("screenshot-thumbnail-containment");
    let root = dir.path.join("thumbs");
    let sibling = dir.path.join("thumbs-sibling");
    std::fs::create_dir_all(&root)?;
    std::fs::create_dir_all(&sibling)?;
    let inside = root.join("inside.webp");
    let outside = sibling.join("outside.webp");
    std::fs::write(&inside, b"webp")?;
    std::fs::write(&outside, b"webp")?;

    assert!(is_path_inside_directory(&inside, &root));
    assert!(!is_path_inside_directory(&outside, &root));
    Ok(())
}

#[test]
fn screenshot_library_file_path_accepts_supported_images_only_inside_the_library() -> Result<()> {
    let dir = TestDir::new("screenshot-library-file-path");
    let root = dir.path.join("VRChat");
    let month = root.join("2026-07");
    let prints = root.join("Prints");
    let sibling = dir.path.join("Other");
    std::fs::create_dir_all(&month)?;
    std::fs::create_dir_all(&prints)?;
    std::fs::create_dir_all(&sibling)?;
    let custom_png = month.join("IMG_4877.PNG");
    let print_png = prints.join("custom.png");
    let outside_png = sibling.join("custom.png");
    let jpeg = month.join("custom.jpg");
    let non_image = month.join("notes.txt");
    std::fs::write(&custom_png, b"png")?;
    std::fs::write(&print_png, b"png")?;
    std::fs::write(&outside_png, b"png")?;
    std::fs::write(&jpeg, b"jpg")?;
    std::fs::write(&non_image, b"notes")?;

    assert!(is_screenshot_library_file_path(&custom_png, &root));
    assert!(!is_screenshot_library_file_path(&print_png, &root));
    assert!(!is_screenshot_library_file_path(&outside_png, &root));
    assert!(is_screenshot_library_file_path(&jpeg, &root));
    assert!(!is_screenshot_library_file_path(&non_image, &root));
    Ok(())
}

#[test]
fn is_managed_screenshot_file_path_accepts_library_and_vrchat_screenshots() -> Result<()> {
    let dir = TestDir::new("screenshot-deletable-accept");
    let photos_dir = dir.path.join("photos");
    std::fs::create_dir_all(&photos_dir)?;
    let library_image = photos_dir.join("holiday.png");
    let vrchat_image = photos_dir.join("VRChat_2026-05-08_00-00-08.000_3840x2160.png");
    write_test_png(&library_image)?;
    write_test_png(&vrchat_image)?;

    assert!(is_managed_screenshot_file_path(&library_image, &photos_dir));
    assert!(is_managed_screenshot_file_path(&vrchat_image, &photos_dir));
    Ok(())
}

#[test]
fn is_managed_screenshot_file_path_rejects_content_assets_and_outside_files() -> Result<()> {
    let dir = TestDir::new("screenshot-deletable-reject");
    let photos_dir = dir.path.join("photos");
    let prints_dir = photos_dir.join("Prints");
    let other_dir = dir.path.join("other");
    std::fs::create_dir_all(&prints_dir)?;
    std::fs::create_dir_all(&other_dir)?;
    let print_image = prints_dir.join("print.png");
    let outside_image = other_dir.join("holiday.png");
    write_test_png(&print_image)?;
    write_test_png(&outside_image)?;

    assert!(!is_managed_screenshot_file_path(&print_image, &photos_dir));
    assert!(!is_managed_screenshot_file_path(
        &outside_image,
        &photos_dir
    ));
    Ok(())
}

#[test]
fn forget_screenshot_file_clears_index_metadata_and_thumbnail_cache() -> Result<()> {
    let dir = TestDir::new("screenshot-forget-file");
    let photos_dir = dir.path.join("photos");
    std::fs::create_dir_all(&photos_dir)?;
    let thumbnail_dir = dir.path.join("ScreenshotThumbs");
    let cache = MetadataCacheDb::new(&dir.path.join("metadataCache.db"))?;
    let photos_root = photos_dir.to_string_lossy().into_owned();
    let removed_path = photos_dir.join("VRChat_2026-05-08_00-00-09.000_3840x2160.png");
    let kept_path = photos_dir.join("VRChat_2026-05-08_00-00-10.000_3840x2160.png");
    write_test_png(&removed_path)?;
    write_test_png(&kept_path)?;
    let removed_path_string = removed_path.to_string_lossy().into_owned();
    let kept_path_string = kept_path.to_string_lossy().into_owned();

    scan_screenshot_library_in(
        &photos_dir,
        &cache,
        Some(&thumbnail_dir),
        true,
        None,
        false,
        None,
    );
    cache.bulk_add(&[
        (removed_path_string.clone(), Some("{}".to_string())),
        (kept_path_string.clone(), Some("{}".to_string())),
    ])?;
    let removed_thumbnail = PathBuf::from(ensure_screenshot_thumbnail(
        &removed_path_string,
        &thumbnail_dir,
        &cache,
        &photos_root,
    )?);
    ensure_screenshot_thumbnail(&kept_path_string, &thumbnail_dir, &cache, &photos_root)?;
    assert!(removed_thumbnail.is_file());

    forget_screenshot_file(&cache, &thumbnail_dir, &removed_path_string)?;

    assert!(!cache.is_cached(&removed_path_string));
    assert!(cache.is_cached(&kept_path_string));
    let folder_images = cache.list_screenshot_folder_images_for_root(&photos_root, &photos_root)?;
    assert_eq!(folder_images.len(), 1);
    assert_eq!(folder_images[0].path, kept_path_string);
    assert!(!removed_thumbnail.is_file());
    let thumbnail_entries = cache.thumbnail_cache_entries();
    assert_eq!(thumbnail_entries.len(), 1);
    assert_eq!(thumbnail_entries[0].source_path, kept_path_string);
    Ok(())
}

fn read_zip_entry_names(path: &Path) -> Vec<String> {
    let file = std::fs::File::open(path).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    let mut names: Vec<String> = (0..archive.len())
        .map(|index| archive.by_index(index).unwrap().name().unwrap().to_string())
        .collect();
    names.sort();
    names
}

#[test]
fn write_screenshots_zip_stores_entries_grouped_by_folder() -> Result<()> {
    let dir = TestDir::new("screenshot-export-grouped");
    let july = dir.path.join("2026-07");
    let may = dir.path.join("2026-05");
    std::fs::create_dir_all(&july)?;
    std::fs::create_dir_all(&may)?;
    write_test_png(&july.join("a.png"))?;
    write_test_png(&july.join("b.png"))?;
    write_test_png(&may.join("a.png"))?;
    let output = dir.path.join("export.zip");

    let entries = plan_screenshot_zip_entries(
        &[
            july.join("a.png").to_string_lossy().into_owned(),
            july.join("b.png").to_string_lossy().into_owned(),
            may.join("a.png").to_string_lossy().into_owned(),
        ],
        true,
    );
    let outcome = write_screenshots_zip(&entries, &output, &|_, _| {}, &|| {}, None)?;

    assert_eq!(outcome.written_files, 3);
    assert_eq!(outcome.skipped_files, 0);
    assert!(!outcome.cancelled);
    assert_eq!(
        read_zip_entry_names(&output),
        vec!["2026-05/a.png", "2026-07/a.png", "2026-07/b.png"]
    );

    let source = std::fs::read(july.join("a.png"))?;
    let file = std::fs::File::open(&output)?;
    let mut archive = zip::ZipArchive::new(file).unwrap();
    let mut stored = Vec::new();
    std::io::Read::read_to_end(&mut archive.by_name("2026-07/a.png").unwrap(), &mut stored)?;
    assert_eq!(stored, source);
    Ok(())
}

#[test]
fn write_screenshots_zip_skips_unreadable_sources_and_reports_progress() -> Result<()> {
    let dir = TestDir::new("screenshot-export-skip");
    let folder = dir.path.join("2026-07");
    std::fs::create_dir_all(&folder)?;
    write_test_png(&folder.join("a.png"))?;
    let output = dir.path.join("export.zip");

    let entries = plan_screenshot_zip_entries(
        &[
            folder.join("a.png").to_string_lossy().into_owned(),
            folder.join("missing.png").to_string_lossy().into_owned(),
        ],
        false,
    );
    let progress = std::sync::Mutex::new(Vec::new());
    let outcome = write_screenshots_zip(
        &entries,
        &output,
        &|written_bytes, written_files| {
            progress
                .lock()
                .unwrap()
                .push((written_bytes, written_files));
        },
        &|| {},
        None,
    )?;

    assert_eq!(outcome.written_files, 1);
    assert_eq!(outcome.skipped_files, 1);
    assert_eq!(read_zip_entry_names(&output), vec!["a.png"]);
    let observed = progress.lock().unwrap();
    assert!(!observed.is_empty());
    assert_eq!(observed.last().unwrap().1, 1);
    Ok(())
}

#[test]
fn write_screenshots_zip_removes_the_partial_archive_when_cancelled() -> Result<()> {
    let dir = TestDir::new("screenshot-export-cancel");
    let folder = dir.path.join("2026-07");
    std::fs::create_dir_all(&folder)?;
    write_test_png(&folder.join("a.png"))?;
    write_test_png(&folder.join("b.png"))?;
    let output = dir.path.join("export.zip");

    let entries = plan_screenshot_zip_entries(
        &[
            folder.join("a.png").to_string_lossy().into_owned(),
            folder.join("b.png").to_string_lossy().into_owned(),
        ],
        false,
    );
    let outcome = write_screenshots_zip(&entries, &output, &|_, _| {}, &|| {}, Some(&|| true))?;

    assert!(outcome.cancelled);
    assert!(!output.exists());
    Ok(())
}

#[test]
fn write_screenshots_zip_fails_when_the_target_cannot_be_created() -> Result<()> {
    let dir = TestDir::new("screenshot-export-bad-target");
    let folder = dir.path.join("2026-07");
    std::fs::create_dir_all(&folder)?;
    write_test_png(&folder.join("a.png"))?;

    let entries = plan_screenshot_zip_entries(
        &[folder.join("a.png").to_string_lossy().into_owned()],
        false,
    );
    let output = dir.path.join("missing-dir").join("export.zip");

    assert!(write_screenshots_zip(&entries, &output, &|_, _| {}, &|| {}, None).is_err());
    Ok(())
}

#[test]
fn external_library_preloads_jpeg_thumbnail_and_keeps_it_when_disconnected() -> Result<()> {
    let dir = TestDir::new("external-screenshot-library");
    let root = dir.path.join("archive");
    let detached = dir.path.join("detached");
    let thumbs = dir.path.join("thumbs");
    std::fs::create_dir(&root)?;
    let jpeg = root.join("photo.jpg");
    image::RgbImage::from_pixel(4, 3, image::Rgb([12, 34, 56]))
        .save(&jpeg)
        .unwrap();
    let root_path = path_string(&root);
    let jpeg_path = path_string(&jpeg);
    let cache = MetadataCacheDb::new(&dir.path.join("metadataCache.db"))?;

    let scan = scan_screenshot_library_in(&root, &cache, Some(&thumbs), false, None, true, None);
    assert_eq!(scan.error, None);
    assert_eq!(scan.indexed, 1);
    let thumbnail = cached_screenshot_thumbnail(&jpeg_path, &thumbs, &cache, &root_path)?
        .expect("the scan generated a thumbnail");
    let images = cache.list_screenshot_folder_images_for_root(&root_path, &root_path)?;
    assert_eq!((images[0].width, images[0].height), (Some(4), Some(3)));
    assert!(images[0].metadata.is_none());

    std::fs::rename(&root, &detached)?;
    let scan = scan_screenshot_library_in(&root, &cache, Some(&thumbs), false, None, true, None);
    assert!(scan.error.is_some());
    assert_eq!(scan.deleted, 0);
    assert_eq!(
        cache
            .list_screenshot_folder_images_for_root(&root_path, &root_path)?
            .len(),
        1
    );
    assert_eq!(
        cached_screenshot_thumbnail(&jpeg_path, &thumbs, &cache, &root_path)?,
        Some(thumbnail.clone())
    );
    assert!(cached_screenshot_thumbnail(&jpeg_path, &thumbs, &cache, "another root")?.is_none());

    std::fs::rename(&detached, &root)?;
    let connection = rusqlite::Connection::open(dir.path.join("metadataCache.db")).unwrap();
    connection
        .execute("UPDATE screenshot_thumbnail_cache SET last_used_at = 0", [])
        .unwrap();
    let scan = scan_screenshot_library_in(&root, &cache, Some(&thumbs), false, None, true, None);
    assert_eq!(scan.skipped, 1);
    let scan = scan_screenshot_library_in(&root, &cache, Some(&thumbs), true, None, true, None);
    assert_eq!(scan.indexed, 1);
    let cached = cache.indexed_thumbnail(&jpeg_path, &root_path)?.unwrap();
    assert_eq!(
        cached.last_used_at, 0,
        "unchanged thumbnails are not rewritten"
    );

    cache.delete_thumbnail_cache_record(&cached.thumb_path);
    let scan = scan_screenshot_library_in(&root, &cache, Some(&thumbs), false, None, true, None);
    assert_eq!(scan.skipped, 1);
    assert!(cache.indexed_thumbnail(&jpeg_path, &root_path)?.is_some());

    image::RgbImage::from_pixel(12, 9, image::Rgb([56, 34, 12]))
        .save(&jpeg)
        .unwrap();
    let scan = scan_screenshot_library_in(&root, &cache, Some(&thumbs), false, None, true, None);
    assert_eq!(scan.indexed, 1);
    let changed = cached_screenshot_thumbnail(&jpeg_path, &thumbs, &cache, &root_path)?.unwrap();
    assert_ne!(changed, thumbnail);
    std::fs::remove_file(jpeg)?;
    let scan = scan_screenshot_library_in(&root, &cache, Some(&thumbs), false, None, true, None);
    assert_eq!(scan.deleted, 1);
    assert!(!Path::new(&changed).is_file());
    Ok(())
}

#[test]
fn an_external_scan_snapshot_cannot_reindex_a_removed_root() -> Result<()> {
    let dir = TestDir::new("removed-external-screenshot-root");
    let root = dir.path.join("archive");
    let thumbs = dir.path.join("thumbs");
    std::fs::create_dir(&root)?;
    write_test_png(&root.join("original.png"))?;
    let cache = MetadataCacheDb::new(&dir.path.join("metadataCache.db"))?;
    let directories =
        ScreenshotDirectories::new(String::new(), Arc::new(MemoryConfigStore::default()))?;
    directories.add(&root)?;
    let snapshot = directories.paths();
    let root_path = &snapshot[1];

    let scan = || {
        scan_screenshot_library_in(
            Path::new(root_path),
            &cache,
            Some(&thumbs),
            false,
            None,
            true,
            Some(&directories),
        )
    };
    assert_eq!(scan().indexed, 1);

    assert!(directories.remove(root_path)?);
    cache.delete_screenshot_root(root_path)?;
    write_test_png(&root.join("new.png"))?;

    assert_eq!(scan().indexed, 0);
    assert!(cache.library_file_states(root_path).is_empty());
    assert!(root.join("original.png").is_file());
    Ok(())
}

#[test]
fn external_folders_overlapping_the_primary_folder_yield_to_it() -> Result<()> {
    let dir = TestDir::new("overlapping-screenshot-roots");
    let primary = dir.path.join("new-primary");
    let nested = primary.join("archive");
    let unrelated = dir.path.join("unrelated");
    std::fs::create_dir_all(&nested)?;
    std::fs::create_dir_all(&unrelated)?;
    write_test_png(&primary.join("managed.png"))?;
    write_test_png(&nested.join("nested.png"))?;
    let config = Arc::new(MemoryConfigStore::default());
    let original = ScreenshotDirectories::new(String::new(), config.clone())?;
    original.add(&nested)?;
    original.add(&unrelated)?;
    let [_, nested_path, unrelated_path]: [String; 3] = original.paths().try_into().unwrap();

    let primary_path = path_string(&primary);
    let restored = ScreenshotDirectories::new(primary_path.clone(), config.clone())?;
    assert_eq!(
        restored.paths(),
        [primary_path.clone(), unrelated_path.clone()]
    );
    let listed = restored.external();
    assert!(listed
        .iter()
        .any(|d| d.path == nested_path && d.overlaps_primary));
    assert!(listed
        .iter()
        .any(|d| d.path == unrelated_path && !d.overlaps_primary));
    let nested_file = nested.join("nested.png");
    assert!(!restored.is_external_path(&nested_file, &nested_file.canonicalize()?));
    assert!(restored.external_containing(&nested_file).is_none());
    assert!(restored.with_external_root(&nested_path, || ()).is_none());

    let cache = MetadataCacheDb::new(&dir.path.join("metadataCache.db"))?;
    let primary_scan = scan_screenshot_library_in(&primary, &cache, None, false, None, false, None);
    assert_eq!(primary_scan.indexed, 2);

    for primary in [nested_path.clone(), path_string(&nested.join("inner"))] {
        let overlapping = ScreenshotDirectories::new(primary.clone(), config.clone())?;
        assert_eq!(overlapping.paths(), [primary, unrelated_path.clone()]);
    }
    Ok(())
}

#[test]
fn external_screenshot_scans_include_ordinary_vrchat_named_directories() -> Result<()> {
    let dir = TestDir::new("external-screenshot-content-names");
    let root = dir.path.join("photos");
    for name in ["Prints", "Stickers", "Emoji"] {
        let folder = root.join(name);
        std::fs::create_dir_all(&folder)?;
        write_test_png(&folder.join("photo.png"))?;
    }
    let cache = MetadataCacheDb::new(&dir.path.join("metadataCache.db"))?;

    let primary_scan = scan_screenshot_library_in(&root, &cache, None, false, None, false, None);
    assert_eq!(primary_scan.indexed, 0);
    let external_scan = scan_screenshot_library_in(&root, &cache, None, false, None, true, None);
    assert_eq!(external_scan.indexed, 3);
    let prints = root.join("Prints");
    let standalone_scan =
        scan_screenshot_library_in(&prints, &cache, None, false, None, true, None);
    assert_eq!(standalone_scan.indexed, 1);
    Ok(())
}
