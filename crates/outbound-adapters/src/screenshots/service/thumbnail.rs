use super::paths::path_string;
use super::{
    encode_screenshot_preview_webp, encode_screenshot_thumbnail_webp, is_path_inside_directory,
    screenshot_image_content_type, screenshot_preview_cache_key, screenshot_thumbnail_cache_key,
    screenshot_thumbnail_source_state, validate_thumbnail_media_source, write_thumbnail_atomically,
    Error, MetadataCacheDb, Path, PathBuf, Result,
};

#[cfg(test)]
use super::{
    add_screenshot_metadata, get_screenshot_metadata, has_vrcx_metadata, png,
    ScreenshotLibraryEntry,
};

fn thumbnail_path(cache_dir: &Path, stored_path: &str) -> PathBuf {
    let stored_path = Path::new(stored_path);
    if stored_path.is_absolute() {
        stored_path.to_path_buf()
    } else {
        cache_dir.join(stored_path)
    }
}

fn remove_thumbnail_file(
    path: &Path,
    record_path: &str,
    cache_dir: &Path,
    cache: &MetadataCacheDb,
) {
    if path.exists() && !is_path_inside_directory(path, cache_dir) {
        return;
    }
    let _ = std::fs::remove_file(path);
    cache.delete_thumbnail_cache_record(record_path);
}

pub(super) fn delete_thumbnail_cache_for_source_paths(
    cache_dir: &Path,
    cache: &MetadataCacheDb,
    source_paths: &[String],
) {
    for source_path in source_paths {
        for entry in cache.thumbnail_cache_entries_for_source(source_path) {
            let path = thumbnail_path(cache_dir, &entry.thumb_path);
            remove_thumbnail_file(&path, &entry.thumb_path, cache_dir, cache);
        }
    }
}

fn delete_stale_thumbnail_cache_for_source(
    cache_dir: &Path,
    cache: &MetadataCacheDb,
    source_path: &str,
    current_cache_key: &str,
) {
    for entry in cache.thumbnail_cache_entries_for_source(source_path) {
        if entry.cache_key != current_cache_key {
            let path = thumbnail_path(cache_dir, &entry.thumb_path);
            remove_thumbnail_file(&path, &entry.thumb_path, cache_dir, cache);
        }
    }
}

pub fn cached_screenshot_thumbnail(
    path: &str,
    cache_dir: &Path,
    cache: &MetadataCacheDb,
    source_root: &str,
) -> Result<Option<String>> {
    let Some(entry) = cache.indexed_thumbnail(path, source_root)? else {
        return Ok(None);
    };
    let key = screenshot_thumbnail_cache_key(path, entry.size_bytes, entry.modified_at);
    let thumb_path = cache_dir.join(format!("{key}.webp"));
    Ok((entry.cache_key == key
        && thumb_path.is_file()
        && is_path_inside_directory(&thumb_path, cache_dir))
    .then(|| path_string(&thumb_path)))
}

fn validate_screenshot_thumbnail_path(path: &Path, source_root: &Path) -> Result<()> {
    if source_root.as_os_str().is_empty() {
        return Err(Error::Custom(
            "VRChat photos folder is not configured.".into(),
        ));
    }
    if !is_path_inside_directory(path, source_root) {
        return Err(Error::Custom(
            "Screenshot thumbnail source is outside the screenshot folder.".into(),
        ));
    }
    if !path.is_file() || screenshot_image_content_type(path).is_none() {
        return Err(Error::Custom("Unsupported screenshot image.".into()));
    }
    Ok(())
}

fn map_thumbnail_media_error(error: vrcx_0_media::Error) -> Error {
    match error {
        vrcx_0_media::Error::Io(error) => Error::Io(error),
        vrcx_0_media::Error::Custom(message) => Error::Custom(message),
    }
}

pub fn ensure_screenshot_thumbnail(
    path: &str,
    cache_dir: &Path,
    cache: &MetadataCacheDb,
    source_root: &str,
) -> Result<String> {
    ensure_screenshot_thumbnail_in_root(path, cache_dir, cache, Path::new(source_root))
}

pub(super) fn ensure_screenshot_thumbnail_in_root(
    path: &str,
    cache_dir: &Path,
    cache: &MetadataCacheDb,
    source_root: &Path,
) -> Result<String> {
    let source_path = PathBuf::from(path);
    validate_screenshot_thumbnail_path(&source_path, source_root)?;

    let (size_bytes, modified_at) =
        screenshot_thumbnail_source_state(&source_path).map_err(map_thumbnail_media_error)?;

    let cache_key = screenshot_thumbnail_cache_key(path, size_bytes, modified_at);
    let thumb_file_name = format!("{cache_key}.webp");
    let thumb_path = cache_dir.join(&thumb_file_name);
    let thumb_path_string = path_string(&thumb_path);

    if thumb_path.is_file() {
        cache.record_thumbnail_cache(path, &thumb_file_name, &cache_key, size_bytes, modified_at);
        return Ok(thumb_path_string);
    }

    validate_thumbnail_media_source(&source_path, size_bytes).map_err(map_thumbnail_media_error)?;
    std::fs::create_dir_all(cache_dir)?;
    let encoded_bytes =
        encode_screenshot_thumbnail_webp(&source_path).map_err(map_thumbnail_media_error)?;
    write_thumbnail_atomically(&thumb_path, &encoded_bytes).map_err(map_thumbnail_media_error)?;

    cache.record_thumbnail_cache(path, &thumb_file_name, &cache_key, size_bytes, modified_at);
    delete_stale_thumbnail_cache_for_source(cache_dir, cache, path, &cache_key);

    Ok(thumb_path_string)
}

pub fn ensure_screenshot_preview(
    path: &str,
    cache_dir: &Path,
    source_root: &str,
) -> Result<String> {
    let source_path = PathBuf::from(path);
    validate_screenshot_thumbnail_path(&source_path, Path::new(source_root))?;
    let (size_bytes, modified_at) =
        screenshot_thumbnail_source_state(&source_path).map_err(map_thumbnail_media_error)?;
    validate_thumbnail_media_source(&source_path, size_bytes).map_err(map_thumbnail_media_error)?;

    let cache_key = screenshot_preview_cache_key(path, size_bytes, modified_at);
    let preview_path = cache_dir.join(format!("{cache_key}.webp"));
    if !preview_path.is_file() {
        std::fs::create_dir_all(cache_dir)?;
        let encoded_bytes =
            encode_screenshot_preview_webp(&source_path).map_err(map_thumbnail_media_error)?;
        write_thumbnail_atomically(&preview_path, &encoded_bytes)
            .map_err(map_thumbnail_media_error)?;
    }
    Ok(path_string(&preview_path))
}

#[cfg(test)]
mod tests;
