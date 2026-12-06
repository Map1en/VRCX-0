use std::time::Duration;

use base64::{engine::general_purpose::STANDARD as B64, Engine};
use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{ChaCha20Poly1305, Nonce};
use reqwest::Client;
use serde::Deserialize;

pub const RECAP_AUDIO_ENDPOINT: &str = "https://api.vrcx-0.dev/v1/recap-audio";
const CLIENT_HEADER: &str = "X-VRCX-0-Client";
const MANIFEST_TIMEOUT: Duration = Duration::from_secs(15);
const FILE_TIMEOUT: Duration = Duration::from_secs(60);
const NONCE_LEN: usize = 12;
const FILE_HASH_LEN: usize = 16;

pub type RecapAudioKey = [u8; 32];

#[derive(Debug, thiserror::Error)]
pub enum RecapAudioError {
    #[error("recap audio transport error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("recap audio rejected ({status})")]
    Rejected { status: u16 },
    #[error("recap audio key is invalid")]
    InvalidKey,
    #[error("recap audio file name is invalid: {0}")]
    InvalidFileName(String),
    #[error("recap audio file failed to decrypt")]
    Unauthenticated,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RecapAudioManifest {
    pub tracks: Vec<RecapAudioManifestTrack>,
    pub key: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RecapAudioManifestTrack {
    pub section: String,
    pub file: String,
    #[serde(default)]
    pub r#loop: bool,
}

#[derive(Clone)]
pub struct RecapAudioClient {
    http: Client,
    endpoint: String,
    client_version: String,
}

impl RecapAudioClient {
    pub fn new(client_version: String) -> Self {
        Self::with_endpoint(RECAP_AUDIO_ENDPOINT.to_string(), client_version)
    }

    pub fn with_endpoint(endpoint: String, client_version: String) -> Self {
        Self {
            http: Client::new(),
            endpoint: endpoint.trim_end_matches('/').to_string(),
            client_version,
        }
    }

    pub async fn manifest(&self) -> Result<RecapAudioManifest, RecapAudioError> {
        let response = self
            .http
            .get(format!("{}/manifest", self.endpoint))
            .header(CLIENT_HEADER, &self.client_version)
            .timeout(MANIFEST_TIMEOUT)
            .send()
            .await?;
        if !response.status().is_success() {
            return Err(RecapAudioError::Rejected {
                status: response.status().as_u16(),
            });
        }
        Ok(response.json().await?)
    }

    pub async fn file(&self, name: &str) -> Result<Vec<u8>, RecapAudioError> {
        if !is_recap_audio_file_name(name) {
            return Err(RecapAudioError::InvalidFileName(name.to_string()));
        }
        let response = self
            .http
            .get(format!("{}/files/{name}", self.endpoint))
            .header(CLIENT_HEADER, &self.client_version)
            .timeout(FILE_TIMEOUT)
            .send()
            .await?;
        if !response.status().is_success() {
            return Err(RecapAudioError::Rejected {
                status: response.status().as_u16(),
            });
        }
        Ok(response.bytes().await?.to_vec())
    }
}

pub fn is_recap_audio_file_name(name: &str) -> bool {
    name.strip_suffix(".bin").is_some_and(|hash| {
        hash.len() == FILE_HASH_LEN
            && hash
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    })
}

pub fn decode_recap_audio_key(encoded: &str) -> Result<RecapAudioKey, RecapAudioError> {
    B64.decode(encoded.trim())
        .ok()
        .and_then(|bytes| RecapAudioKey::try_from(bytes).ok())
        .ok_or(RecapAudioError::InvalidKey)
}

pub fn open_recap_audio(sealed: &[u8], key: &RecapAudioKey) -> Result<Vec<u8>, RecapAudioError> {
    let Some((nonce, ciphertext)) = sealed.split_at_checked(NONCE_LEN) else {
        return Err(RecapAudioError::Unauthenticated);
    };
    let nonce = Nonce::try_from(nonce).map_err(|_| RecapAudioError::Unauthenticated)?;
    ChaCha20Poly1305::new(&(*key).into())
        .decrypt(&nonce, ciphertext)
        .map_err(|_| RecapAudioError::Unauthenticated)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seal(plain: &[u8], key: &RecapAudioKey, nonce: [u8; NONCE_LEN]) -> Vec<u8> {
        let ciphertext = ChaCha20Poly1305::new(&(*key).into())
            .encrypt(&Nonce::from(nonce), plain)
            .unwrap();
        [nonce.as_slice(), &ciphertext].concat()
    }

    #[test]
    fn opens_sealed_audio() {
        let key = [7u8; 32];
        let sealed = seal(b"webm bytes", &key, [3u8; NONCE_LEN]);
        assert_eq!(open_recap_audio(&sealed, &key).unwrap(), b"webm bytes");
    }

    #[test]
    fn rejects_wrong_key_and_tampering() {
        let key = [7u8; 32];
        let mut sealed = seal(b"webm bytes", &key, [3u8; NONCE_LEN]);
        assert!(open_recap_audio(&sealed, &[8u8; 32]).is_err());
        let last = sealed.len() - 1;
        sealed[last] ^= 1;
        assert!(open_recap_audio(&sealed, &key).is_err());
        assert!(open_recap_audio(&[0u8; 4], &key).is_err());
    }

    #[test]
    fn decodes_only_32_byte_keys() {
        assert_eq!(
            decode_recap_audio_key(&B64.encode([1u8; 32])).unwrap(),
            [1u8; 32]
        );
        assert!(decode_recap_audio_key(&B64.encode([1u8; 16])).is_err());
        assert!(decode_recap_audio_key("not base64!").is_err());
    }

    #[test]
    fn accepts_only_hashed_file_names() {
        assert!(is_recap_audio_file_name("6ed259bdaf1b5489.bin"));
        assert!(!is_recap_audio_file_name("6ED259BDAF1B5489.bin"));
        assert!(!is_recap_audio_file_name("6ed259bdaf1b548.bin"));
        assert!(!is_recap_audio_file_name("../6ed259bdaf1b54.bin"));
        assert!(!is_recap_audio_file_name("6ed259bdaf1b5489.webm"));
    }

    #[test]
    fn reads_manifest_from_worker() {
        let manifest: RecapAudioManifest = serde_json::from_str(
            r#"{"version":1,"tracks":[{"section":"opening","title":"Dancer","artist":"x","file":"6ed259bdaf1b5489.bin","durationMs":87541,"loop":true}],"key":"k"}"#,
        )
        .unwrap();
        assert_eq!(manifest.tracks[0].section, "opening");
        assert!(manifest.tracks[0].r#loop);
        assert_eq!(manifest.key, "k");
    }
}
