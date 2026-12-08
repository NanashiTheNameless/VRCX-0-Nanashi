//! Fork: Year in review music, downloaded from the `data-assets` release only
//! while a recap is open and kept in memory. Nothing is written to disk;
//! `release` drops the tracks when the recap closes.
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use vrcx_0_application_core::Error as ApplicationError;
use vrcx_0_contracts::annual_recap::{AnnualRecapMusic, AnnualRecapMusicTrack};
use vrcx_0_integrations::recap_music::{RecapMusicClient, RecapMusicError};

use crate::Result;

#[derive(Default)]
pub struct RecapMusicRuntime {
    tracks: Mutex<HashMap<String, Arc<[u8]>>>,
    preparing: tokio::sync::Mutex<()>,
    generation: AtomicU64,
}

fn music_error(error: RecapMusicError) -> crate::Error {
    ApplicationError::Custom(error.to_string()).into()
}

impl RecapMusicRuntime {
    /// Downloads the signed list and every listed track into memory. A track
    /// that fails is skipped; the recap plays the rest.
    pub async fn prepare(&self) -> Result<AnnualRecapMusic> {
        let _preparing = self.preparing.lock().await;
        let generation = self.generation.load(Ordering::SeqCst);
        let client = RecapMusicClient::new().map_err(music_error)?;
        let manifest = client.manifest().await.map_err(music_error)?;
        let mut tracks = HashMap::new();
        let mut listed = Vec::new();
        let mut failure = None;
        for track in &manifest.tracks {
            if self.generation.load(Ordering::SeqCst) != generation {
                return Ok(AnnualRecapMusic::default());
            }
            let audio = match self.cached(&track.section, generation) {
                Some(audio) => audio,
                None => match client.track(track).await {
                    Ok(audio) => Arc::from(audio),
                    Err(error) => {
                        tracing::warn!(error = %error, file = %track.file, "skipping recap music track");
                        failure = Some(error);
                        continue;
                    }
                },
            };
            tracks.insert(track.section.clone(), audio);
            listed.push(AnnualRecapMusicTrack {
                section: track.section.clone(),
                loops: track.r#loop,
                title: track.title.clone(),
                artist: track.artist.clone(),
            });
        }
        let complete = match failure {
            Some(error) if listed.is_empty() => return Err(music_error(error)),
            Some(_) => false,
            None => true,
        };
        // A recap closed while downloading must not leave the music behind.
        if self.generation.load(Ordering::SeqCst) != generation {
            return Ok(AnnualRecapMusic::default());
        }
        *self.tracks.lock().unwrap_or_else(PoisonError::into_inner) = tracks;
        Ok(AnnualRecapMusic {
            tracks: listed,
            complete,
        })
    }

    fn cached(&self, section: &str, generation: u64) -> Option<Arc<[u8]>> {
        if self.generation.load(Ordering::SeqCst) != generation {
            return None;
        }
        self.track(section)
    }

    /// Drops every downloaded track and cancels a download in progress.
    pub fn release(&self) {
        self.generation.fetch_add(1, Ordering::SeqCst);
        self.tracks
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
    }

    pub fn track(&self, section: &str) -> Option<Arc<[u8]>> {
        self.tracks
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(section)
            .cloned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn release_drops_every_track() {
        let runtime = RecapMusicRuntime::default();
        runtime
            .tracks
            .lock()
            .unwrap()
            .insert("opening".into(), Arc::from(vec![1u8, 2, 3]));
        assert!(runtime.track("opening").is_some());
        runtime.release();
        assert!(runtime.track("opening").is_none());
        assert_eq!(runtime.generation.load(Ordering::SeqCst), 1);
    }
}
