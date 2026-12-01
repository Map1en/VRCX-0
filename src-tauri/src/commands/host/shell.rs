#![allow(non_snake_case)]

use std::path::PathBuf;

use tauri::{AppHandle, Manager, State};

use crate::commands::blocking::run_blocking;
use crate::error::AppError;
use crate::state::AppState;
use vrcx_0_host_desktop::shell_actions;

use vrcx_0_host_desktop::host_capabilities::{require_host_capability, HostCapability};
use vrcx_0_runtime_host_desktop::{background_image_files_from_paths, BACKGROUND_IMAGE_EXTENSIONS};

fn with_fixed_extension(mut path: PathBuf, extension: Option<&str>) -> PathBuf {
    let Some(extension) = extension
        .map(|value| value.trim_start_matches('.'))
        .filter(|value| !value.is_empty())
    else {
        return path;
    };
    if path.extension().and_then(|value| value.to_str()) != Some(extension) {
        path.set_extension(extension);
    }
    path
}

#[tauri::command]
#[specta::specta]
pub async fn app__open_link(url: String) -> Result<(), AppError> {
    run_blocking("open link", move || shell_actions::open_link(&url)).await
}

#[tauri::command]
#[specta::specta]
pub async fn app__open_discord_profile(discord_id: String) -> Result<(), AppError> {
    run_blocking("open discord profile", move || {
        shell_actions::open_discord_profile(&discord_id)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn app__get_file_base64(app_handle: AppHandle, path: String) -> Result<String, AppError> {
    run_blocking("read file base64", move || -> Result<_, AppError> {
        app_handle
            .state::<AppState>()
            .runtime_host()
            .ensure_host_read_allowed(&path)?;
        Ok(shell_actions::file_base64(&path)?)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn app__read_config_file_safe() -> Result<String, AppError> {
    require_host_capability(HostCapability::VrchatPathDiscovery)?;
    run_blocking(
        "read vrchat config file",
        shell_actions::read_config_file_safe,
    )
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn app__write_config_file(json: String) -> Result<(), AppError> {
    require_host_capability(HostCapability::VrchatPathDiscovery)?;
    let normalized_json = shell_actions::normalize_config_file_json(&json)?;
    run_blocking("write vrchat config file", move || {
        shell_actions::write_config_file(&normalized_json)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn app__disable_vrchat_rich_presence(
) -> Result<shell_actions::VrchatRichPresenceDisableResult, AppError> {
    require_host_capability(HostCapability::VrchatPathDiscovery)?;
    run_blocking(
        "disable vrchat rich presence",
        shell_actions::disable_vrchat_rich_presence,
    )
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn app__vrchat_cache_location_would_change(json: String) -> Result<bool, AppError> {
    require_host_capability(HostCapability::VrchatPathDiscovery)?;
    let normalized_json = shell_actions::normalize_config_file_json(&json)?;
    run_blocking("vrchat cache location check", move || {
        shell_actions::vrchat_cache_location_would_change(&normalized_json)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn app__write_config_file_with_cache_cleanup(
    json: String,
) -> Result<shell_actions::VrchatConfigWriteResult, AppError> {
    require_host_capability(HostCapability::VrchatPathDiscovery)?;
    run_blocking("write config and clean cache", move || {
        let normalized_json = shell_actions::normalize_config_file_json(&json)?;
        shell_actions::write_config_file_with_cache_cleanup(&normalized_json)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn app__open_vrcx_app_data_folder(state: State<'_, AppState>) -> Result<bool, AppError> {
    let app_data_path = state.runtime_host().app_data_path().to_path_buf();
    run_blocking("open vrcx app data folder", move || {
        shell_actions::open_existing_folder(&app_data_path)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn app__open_vrc_app_data_folder() -> Result<bool, AppError> {
    require_host_capability(HostCapability::VrchatPathDiscovery)?;
    run_blocking(
        "open vrc app data folder",
        shell_actions::open_vrc_app_data_folder,
    )
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn app__open_vrc_photos_folder() -> Result<bool, AppError> {
    require_host_capability(HostCapability::VrchatPathDiscovery)?;
    run_blocking(
        "open vrc photos folder",
        shell_actions::open_vrc_photos_folder,
    )
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn app__open_ugc_photos_folder(
    state: State<'_, AppState>,
    ugc_path: Option<String>,
) -> Result<bool, AppError> {
    if let Some(path) = ugc_path.as_deref().filter(|path| !path.is_empty()) {
        state.runtime_host().ensure_host_read_allowed(path)?;
    } else {
        require_host_capability(HostCapability::VrchatPathDiscovery)?;
    }
    run_blocking("open ugc photos folder", move || {
        shell_actions::open_ugc_photos_folder(ugc_path)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn app__open_vrc_screenshots_folder() -> Result<bool, AppError> {
    require_host_capability(HostCapability::ScreenshotCache)?;
    run_blocking(
        "open vrc screenshots folder",
        shell_actions::open_vrc_screenshots_folder,
    )
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn app__open_crash_vrc_crash_dumps() -> Result<bool, AppError> {
    require_host_capability(HostCapability::VrchatPathDiscovery)?;
    run_blocking(
        "open crash dumps folder",
        shell_actions::open_crash_dumps_folder,
    )
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn app__open_folder_and_select_item(
    state: State<'_, AppState>,
    path: String,
    is_folder: Option<bool>,
) -> Result<(), AppError> {
    state.runtime_host().ensure_host_read_allowed(&path)?;
    run_blocking("open folder and select item", move || {
        shell_actions::open_folder_and_select_item(&path, is_folder.unwrap_or(false))
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn app__open_file_selector_dialog(
    state: State<'_, AppState>,
    app_handle: AppHandle,
    default_path: Option<String>,
    default_ext: Option<String>,
    default_filter: Option<String>,
) -> Result<String, AppError> {
    use tauri_plugin_dialog::DialogExt;

    let mut builder = app_handle.dialog().file();

    if let Some(ref path) = default_path {
        let p = PathBuf::from(path);
        if p.is_dir() {
            builder = builder.set_directory(p);
        } else if let Some(parent) = p.parent() {
            if parent.is_dir() {
                builder = builder.set_directory(parent);
            }
        }
    }

    if let Some(ref filter) = default_filter {
        for pair in filter.split('|').collect::<Vec<_>>().chunks(2) {
            if pair.len() == 2 {
                let name = pair[0].trim();
                let exts: Vec<&str> = pair[1]
                    .split(';')
                    .map(|e| e.trim().trim_start_matches("*."))
                    .collect();
                builder = builder.add_filter(name, &exts);
            }
        }
    } else if let Some(ref ext) = default_ext {
        let ext_clean = ext.trim_start_matches('.');
        builder = builder.add_filter(ext_clean, &[ext_clean]);
    }

    let result = super::dialog::pick_file(builder).await;

    match result {
        Some(file_path) => {
            let path_str = match file_path {
                tauri_plugin_dialog::FilePath::Path(p) => p.to_string_lossy().to_string(),
                other => other.to_string(),
            };
            state.runtime_host().register_host_file_access(&path_str);
            Ok(path_str)
        }
        None => Ok(String::new()),
    }
}

#[tauri::command]
#[specta::specta]
pub async fn app__save_file_selector_dialog(
    state: State<'_, AppState>,
    app_handle: AppHandle,
    default_path: Option<String>,
    default_name: Option<String>,
    default_ext: Option<String>,
    default_filter: Option<String>,
) -> Result<String, AppError> {
    use tauri_plugin_dialog::DialogExt;

    let mut builder = app_handle.dialog().file();

    if let Some(ref path) = default_path {
        let p = PathBuf::from(path);
        if p.is_dir() {
            builder = builder.set_directory(p);
        } else if let Some(parent) = p.parent() {
            if parent.is_dir() {
                builder = builder.set_directory(parent);
            }
        }
    }

    if let Some(ref name) = default_name {
        if !name.trim().is_empty() {
            builder = builder.set_file_name(name);
        }
    }

    if let Some(ref filter) = default_filter {
        for pair in filter.split('|').collect::<Vec<_>>().chunks(2) {
            if pair.len() == 2 {
                let name = pair[0].trim();
                let exts: Vec<&str> = pair[1]
                    .split(';')
                    .map(|e| e.trim().trim_start_matches("*."))
                    .collect();
                builder = builder.add_filter(name, &exts);
            }
        }
    } else if let Some(ref ext) = default_ext {
        let ext_clean = ext.trim_start_matches('.');
        builder = builder.add_filter(ext_clean, &[ext_clean]);
    }

    let result = super::dialog::save_file(builder).await;

    match result {
        Some(file_path) => {
            let path = match file_path {
                tauri_plugin_dialog::FilePath::Path(p) => p,
                other => PathBuf::from(other.to_string()),
            };
            let path = with_fixed_extension(path, default_ext.as_deref());
            let path_str = path.to_string_lossy().to_string();
            state.runtime_host().register_host_file_access(&path_str);
            Ok(path_str)
        }
        None => Ok(String::new()),
    }
}

#[tauri::command]
#[specta::specta]
pub async fn app__open_background_image_files_selector_dialog(
    state: State<'_, AppState>,
    app_handle: AppHandle,
    default_path: Option<String>,
) -> Result<Vec<String>, AppError> {
    use tauri_plugin_dialog::DialogExt;

    let mut builder = app_handle
        .dialog()
        .file()
        .add_filter("Images", &BACKGROUND_IMAGE_EXTENSIONS);

    if let Some(ref path) = default_path {
        let p = PathBuf::from(path);
        if p.is_dir() {
            builder = builder.set_directory(p);
        } else if let Some(parent) = p.parent() {
            if parent.is_dir() {
                builder = builder.set_directory(parent);
            }
        }
    }

    let result = super::dialog::pick_files(builder).await;
    let Some(file_paths) = result else {
        return Ok(Vec::new());
    };

    let files = background_image_files_from_paths(
        file_paths
            .into_iter()
            .map(|file_path| match file_path {
                tauri_plugin_dialog::FilePath::Path(path) => path.to_string_lossy().to_string(),
                other => other.to_string(),
            })
            .collect(),
    );
    for file in &files {
        state.runtime_host().register_host_file_access(file);
    }
    Ok(files)
}

#[tauri::command]
#[specta::specta]
pub async fn app__open_folder_selector_dialog(
    state: State<'_, AppState>,
    app_handle: AppHandle,
    default_path: Option<String>,
) -> Result<String, AppError> {
    use tauri_plugin_dialog::DialogExt;

    let mut builder = app_handle.dialog().file();

    if let Some(ref path) = default_path {
        let p = PathBuf::from(path);
        if p.is_dir() {
            builder = builder.set_directory(p);
        } else if let Some(parent) = p.parent() {
            if parent.is_dir() {
                builder = builder.set_directory(parent);
            }
        }
    }

    let result = super::dialog::pick_folder(builder).await;

    match result {
        Some(folder_path) => {
            let path_str = match folder_path {
                tauri_plugin_dialog::FilePath::Path(p) => p.to_string_lossy().to_string(),
                other => other.to_string(),
            };
            state.runtime_host().register_host_file_access(&path_str);
            Ok(path_str)
        }
        None => Ok(String::new()),
    }
}

#[tauri::command]
#[specta::specta]
pub async fn app__save_vrc_reg_json_file(
    state: State<'_, AppState>,
    app_handle: AppHandle,
    default_path: Option<String>,
    default_name: String,
    json: String,
) -> Result<String, AppError> {
    use tauri_plugin_dialog::DialogExt;

    let mut builder = app_handle.dialog().file();

    if let Some(ref path) = default_path {
        let p = PathBuf::from(path);
        if p.is_dir() {
            builder = builder.set_directory(p);
        } else if let Some(parent) = p.parent() {
            if parent.is_dir() {
                builder = builder.set_directory(parent);
            }
        }
    }

    if !default_name.trim().is_empty() {
        builder = builder.set_file_name(&default_name);
    }

    builder = builder.add_filter("JSON Files", &["json"]);

    let result = super::dialog::save_file(builder).await;

    match result {
        Some(file_path) => {
            let path = match file_path {
                tauri_plugin_dialog::FilePath::Path(p) => p,
                other => PathBuf::from(other.to_string()),
            };

            shell_actions::write_string_file(&path, &json)?;
            state.runtime_host().register_host_file_access(&path);
            Ok(path.to_string_lossy().to_string())
        }
        None => Ok(String::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::with_fixed_extension;
    use std::path::PathBuf;

    #[test]
    fn save_path_keeps_the_name_and_forces_the_selected_extension() {
        assert_eq!(
            with_fixed_extension(PathBuf::from("Custom name.zip"), Some(".vrcx0backup")),
            PathBuf::from("Custom name.vrcx0backup")
        );
        assert_eq!(
            with_fixed_extension(
                PathBuf::from("Custom name.vrcx0backup"),
                Some(".vrcx0backup")
            ),
            PathBuf::from("Custom name.vrcx0backup")
        );
    }
}
