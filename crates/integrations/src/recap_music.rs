//! Fork: background music for the Year in review.
//!
//! The tracks are CC0 files from `data/recap-music`, published by the Data
//! Assets workflow on the `data-assets` release with a `recap-music.json`
//! list signed by the app updater key. Nothing is built into the app: the
//! list and files are downloaded only while a recap is open, and each file is
//! used only when its size and SHA-256 match the signed list. Upstream's
//! `vrcx-0.dev` music service is never contacted.
use std::time::Duration;

use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::global_badges::{data_assets_client, download, verify_signature, GlobalBadgesError};

pub const RECAP_MUSIC_BASE_URL: &str =
    "https://github.com/NanashiTheNameless/VRCX-0-Nanashi/releases/download/data-assets/";
pub const RECAP_MUSIC_MANIFEST_FILE: &str = "recap-music.json";
pub const RECAP_MUSIC_SECTIONS: [&str; 4] = ["opening", "travel", "people", "photos"];

const MAX_MANIFEST_BYTES: usize = 64 * 1024;
const MAX_SIGNATURE_BYTES: usize = 4096;
pub const MAX_TRACK_BYTES: u64 = 16 * 1024 * 1024;
const MANIFEST_TIMEOUT: Duration = Duration::from_secs(20);
const TRACK_TIMEOUT: Duration = Duration::from_secs(90);
const TEXT_MAX: usize = 120;

#[derive(Debug, thiserror::Error)]
pub enum RecapMusicError {
    #[error("recap music could not be downloaded: {0}")]
    Download(String),
    #[error("recap music list signature is not valid: {0}")]
    Signature(String),
    #[error("recap music list could not be read: {0}")]
    Parse(String),
    #[error("recap music file {0} does not match the signed list")]
    Mismatch(String),
}

impl From<GlobalBadgesError> for RecapMusicError {
    fn from(error: GlobalBadgesError) -> Self {
        match error {
            GlobalBadgesError::Download(message) => Self::Download(message),
            GlobalBadgesError::Signature(message) => Self::Signature(message),
            GlobalBadgesError::Parse(message) => Self::Parse(message),
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct RecapMusicManifest {
    pub revision: i64,
    pub tracks: Vec<RecapMusicTrack>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct RecapMusicTrack {
    pub section: String,
    pub file: String,
    pub title: String,
    pub artist: String,
    pub license: String,
    pub source: String,
    #[serde(default)]
    pub r#loop: bool,
    pub bytes: u64,
    pub sha256: String,
}

fn is_track_file_name(name: &str) -> bool {
    name.strip_prefix("recap-music-")
        .and_then(|rest| rest.strip_suffix(".webm"))
        .is_some_and(|stem| {
            !stem.is_empty()
                && stem
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
        })
}

fn is_sha256_hex(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn is_display_text(value: &str) -> bool {
    !value.trim().is_empty() && value.chars().count() <= TEXT_MAX
}

/// Parses a verified list, keeping only well-formed tracks for known
/// sections, one per section.
pub fn parse_manifest(data: &[u8]) -> Result<RecapMusicManifest, RecapMusicError> {
    let mut manifest: RecapMusicManifest =
        serde_json::from_slice(data).map_err(|error| RecapMusicError::Parse(error.to_string()))?;
    let mut seen = Vec::new();
    manifest.tracks.retain(|track| {
        let valid = RECAP_MUSIC_SECTIONS.contains(&track.section.as_str())
            && !seen.contains(&track.section)
            && is_track_file_name(&track.file)
            && is_sha256_hex(&track.sha256)
            && track.bytes > 0
            && track.bytes <= MAX_TRACK_BYTES
            && is_display_text(&track.title)
            && is_display_text(&track.artist);
        if valid {
            seen.push(track.section.clone());
        } else {
            tracing::debug!(file = %track.file, "skipping an invalid recap music entry");
        }
        valid
    });
    Ok(manifest)
}

/// Checks a downloaded file against its entry in the signed list.
pub fn verify_track(track: &RecapMusicTrack, data: &[u8]) -> Result<(), RecapMusicError> {
    let digest: String = Sha256::digest(data)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    if data.len() as u64 != track.bytes || digest != track.sha256 {
        return Err(RecapMusicError::Mismatch(track.file.clone()));
    }
    Ok(())
}

pub struct RecapMusicClient {
    http: reqwest::Client,
    base_url: String,
}

impl RecapMusicClient {
    pub fn new() -> Result<Self, RecapMusicError> {
        Ok(Self {
            http: data_assets_client("recap-music", TRACK_TIMEOUT)?,
            base_url: RECAP_MUSIC_BASE_URL.to_string(),
        })
    }

    /// Downloads the list and its signature and returns the list once the
    /// signature checks out.
    pub async fn manifest(&self) -> Result<RecapMusicManifest, RecapMusicError> {
        let url = format!("{}{RECAP_MUSIC_MANIFEST_FILE}", self.base_url);
        let data = tokio::time::timeout(
            MANIFEST_TIMEOUT,
            download(&self.http, &url, MAX_MANIFEST_BYTES),
        )
        .await
        .map_err(|_| RecapMusicError::Download("timed out".into()))??;
        let signature = download(&self.http, &format!("{url}.sig"), MAX_SIGNATURE_BYTES).await?;
        let signature = String::from_utf8(signature)
            .map_err(|error| RecapMusicError::Signature(error.to_string()))?;
        verify_signature(&data, &signature)?;
        parse_manifest(&data)
    }

    /// Downloads one track and returns it once it matches the signed list.
    pub async fn track(&self, track: &RecapMusicTrack) -> Result<Vec<u8>, RecapMusicError> {
        if !is_track_file_name(&track.file) {
            return Err(RecapMusicError::Mismatch(track.file.clone()));
        }
        let url = format!("{}{}", self.base_url, track.file);
        let data = download(&self.http, &url, track.bytes as usize).await?;
        verify_track(track, &data)?;
        Ok(data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(section: &str, file: &str) -> serde_json::Value {
        serde_json::json!({
            "section": section,
            "file": file,
            "title": "Title",
            "artist": "Artist",
            "license": "CC0-1.0",
            "source": "https://opengameart.org/",
            "loop": true,
            "bytes": 3,
            "sha256": "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
        })
    }

    #[test]
    fn keeps_one_valid_track_per_known_section() {
        let data = serde_json::json!({
            "revision": 1,
            "tracks": [
                entry("opening", "recap-music-opening.webm"),
                entry("opening", "recap-music-opening-2.webm"),
                entry("credits", "recap-music-credits.webm"),
                entry("travel", "../recap-music-travel.webm"),
                entry("people", "recap-music-people.mp3"),
                entry("photos", "recap-music-photos.webm"),
            ],
        });
        let manifest = parse_manifest(data.to_string().as_bytes()).unwrap();
        let files: Vec<&str> = manifest.tracks.iter().map(|t| t.file.as_str()).collect();
        assert_eq!(
            files,
            ["recap-music-opening.webm", "recap-music-photos.webm"]
        );
        assert!(manifest.tracks[0].r#loop);
    }

    #[test]
    fn a_file_is_used_only_when_it_matches_the_signed_list() {
        let track: RecapMusicTrack =
            serde_json::from_value(entry("opening", "recap-music-opening.webm")).unwrap();
        assert!(verify_track(&track, b"abc").is_ok());
        assert!(verify_track(&track, b"abd").is_err());
        assert!(verify_track(&track, b"abcd").is_err());
    }

    #[test]
    fn the_repository_track_list_uses_known_sections_and_cc0() {
        let source: serde_json::Value = serde_json::from_str(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../data/recap-music/tracks.json"
        )))
        .unwrap();
        for track in source["tracks"].as_array().unwrap() {
            assert!(RECAP_MUSIC_SECTIONS.contains(&track["section"].as_str().unwrap()));
            assert!(is_track_file_name(track["file"].as_str().unwrap()));
            assert_eq!(track["license"], "CC0-1.0");
        }
    }

    #[test]
    fn downloads_only_from_the_fork_data_assets_release() {
        assert!(RECAP_MUSIC_BASE_URL.starts_with(
            "https://github.com/NanashiTheNameless/VRCX-0-Nanashi/releases/download/data-assets/"
        ));
        assert!(!RECAP_MUSIC_BASE_URL.contains("vrcx-0.dev"));
    }
}
