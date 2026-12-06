use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use vrcx_0_application_core::Error as ApplicationError;
use vrcx_0_contracts::annual_recap::{AnnualRecapAudio, AnnualRecapAudioTrack};
use vrcx_0_integrations::recap_audio::{
    decode_recap_audio_key, is_recap_audio_file_name, open_recap_audio, RecapAudioClient,
    RecapAudioError, RecapAudioKey,
};

use crate::Result;

pub struct RecapAudioRuntime {
    cache_dir: PathBuf,
    tracks: Mutex<HashMap<String, Arc<[u8]>>>,
    preparing: tokio::sync::Mutex<()>,
}

fn audio_error(error: RecapAudioError) -> crate::Error {
    ApplicationError::Custom(error.to_string()).into()
}

fn read_cached(path: &Path, key: &RecapAudioKey) -> Option<Vec<u8>> {
    let sealed = std::fs::read(path).ok()?;
    open_recap_audio(&sealed, key).ok()
}

fn write_cached(dir: &Path, name: &str, sealed: &[u8]) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let partial = dir.join(format!("{name}.part"));
    std::fs::write(&partial, sealed)?;
    std::fs::rename(&partial, dir.join(name))
}

fn prune_cache(dir: &Path, keep: &HashSet<&str>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        if !keep.contains(name) {
            if let Err(error) = std::fs::remove_file(entry.path()) {
                tracing::warn!(error = %error, file = name, "failed to prune recap audio cache");
            }
        }
    }
}

impl RecapAudioRuntime {
    pub fn new(cache_dir: PathBuf) -> Self {
        Self {
            cache_dir,
            tracks: Mutex::new(HashMap::new()),
            preparing: tokio::sync::Mutex::new(()),
        }
    }

    pub async fn prepare(&self, client_version: String) -> Result<AnnualRecapAudio> {
        let _preparing = self.preparing.lock().await;
        let client = RecapAudioClient::new(client_version);
        let manifest = client.manifest().await.map_err(audio_error)?;
        let key = decode_recap_audio_key(&manifest.key).map_err(audio_error)?;
        let mut tracks = HashMap::new();
        let mut listed = Vec::new();
        let mut failure = None;
        for track in &manifest.tracks {
            if !is_recap_audio_file_name(&track.file) {
                return Err(audio_error(RecapAudioError::InvalidFileName(
                    track.file.clone(),
                )));
            }
            let path = self.cache_dir.join(&track.file);
            let audio = match read_cached(&path, &key) {
                Some(audio) => audio,
                None => match self.fetch(&client, &track.file, &key).await {
                    Ok(audio) => audio,
                    Err(error) => {
                        tracing::warn!(error = %error, file = %track.file, "skipping recap audio track");
                        failure = Some(error);
                        continue;
                    }
                },
            };
            tracks.insert(track.section.clone(), Arc::from(audio));
            listed.push(AnnualRecapAudioTrack {
                section: track.section.clone(),
                loops: track.r#loop,
            });
        }
        let keep: HashSet<&str> = manifest
            .tracks
            .iter()
            .map(|track| track.file.as_str())
            .collect();
        prune_cache(&self.cache_dir, &keep);
        let complete = match failure {
            Some(error) if listed.is_empty() => return Err(error),
            Some(_) => false,
            None => true,
        };
        *self
            .tracks
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = tracks;
        Ok(AnnualRecapAudio {
            tracks: listed,
            complete,
        })
    }

    async fn fetch(
        &self,
        client: &RecapAudioClient,
        file: &str,
        key: &RecapAudioKey,
    ) -> Result<Vec<u8>> {
        let sealed = client.file(file).await.map_err(audio_error)?;
        let audio = open_recap_audio(&sealed, key).map_err(audio_error)?;
        if let Err(error) = write_cached(&self.cache_dir, file, &sealed) {
            tracing::warn!(error = %error, "failed to cache recap audio");
        }
        Ok(audio)
    }

    pub fn track(&self, section: &str) -> Option<Arc<[u8]>> {
        self.tracks
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(section)
            .cloned()
    }
}
