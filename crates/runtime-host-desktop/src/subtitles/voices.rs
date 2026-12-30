//! Numbers the voices heard in an instance.
//!
//! What a voice sounds like is only kept in memory, and forgotten when the
//! instance changes. A number never says which user is speaking.

/// Shorter pieces do not say enough about a voice.
const MIN_SECONDS: f32 = 1.0;
/// Short pieces may match a known voice but not start a new one.
const MIN_NEW_VOICE_SECONDS: f32 = 1.5;
/// Similarity from -1 to 1. Different people stay below 0.4 in nearly every
/// case, the same person is mostly above 0.5.
const SAME_VOICE: f32 = 0.42;
/// Afterwards new sound counts less, so one bad match cannot turn a voice
/// into another.
const MAX_WEIGHT: f32 = 20.0;
const MAX_VOICES: usize = 200;

struct Voice {
    average: Vec<f32>,
    weight: f32,
}

#[derive(Default)]
pub(super) struct VoiceBook {
    place: String,
    voices: Vec<Voice>,
}

fn similarity(left: &[f32], right: &[f32]) -> f32 {
    left.iter().zip(right).map(|(a, b)| a * b).sum()
}

impl VoiceBook {
    pub(super) fn worth_checking(seconds: f32) -> bool {
        seconds >= MIN_SECONDS
    }

    pub(super) fn clear(&mut self) {
        self.voices.clear();
    }

    /// The number of the voice, starting at 1, or `None` when it is unclear.
    /// `fingerprint` has length 1.
    pub(super) fn identify(
        &mut self,
        place: &str,
        fingerprint: &[f32],
        seconds: f32,
    ) -> Option<u32> {
        if self.place != place {
            self.place = place.into();
            self.clear();
        }
        let closest = self
            .voices
            .iter()
            .enumerate()
            .map(|(index, voice)| (index, similarity(&voice.average, fingerprint)))
            .max_by(|(_, left), (_, right)| left.total_cmp(right))
            .filter(|(_, similarity)| *similarity >= SAME_VOICE);
        let index = if let Some((index, _)) = closest {
            self.voices[index].learn(fingerprint, seconds);
            index
        } else {
            if seconds < MIN_NEW_VOICE_SECONDS || self.voices.len() >= MAX_VOICES {
                return None;
            }
            self.voices.push(Voice {
                average: fingerprint.to_vec(),
                weight: seconds,
            });
            self.voices.len() - 1
        };
        u32::try_from(index + 1).ok()
    }
}

impl Voice {
    fn learn(&mut self, fingerprint: &[f32], seconds: f32) {
        for (average, value) in self.average.iter_mut().zip(fingerprint) {
            *average = *average * self.weight + value * seconds;
        }
        let length = similarity(&self.average, &self.average).sqrt();
        if length > f32::EPSILON {
            for average in &mut self.average {
                *average /= length;
            }
        }
        self.weight = (self.weight + seconds).min(MAX_WEIGHT);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A voice at an angle, so the similarity of two is the cosine between.
    fn voice(degrees: f32) -> [f32; 2] {
        let angle = degrees.to_radians();
        [angle.cos(), angle.sin()]
    }

    #[test]
    fn known_voices_keep_their_number() {
        let mut book = VoiceBook::default();
        assert_eq!(book.identify("a", &voice(0.0), 3.0), Some(1));
        assert_eq!(book.identify("a", &voice(90.0), 3.0), Some(2));
        assert_eq!(book.identify("a", &voice(10.0), 3.0), Some(1));
        assert_eq!(book.identify("a", &voice(80.0), 1.0), Some(2));
    }

    #[test]
    fn short_pieces_never_start_a_new_voice() {
        let mut book = VoiceBook::default();
        assert_eq!(book.identify("a", &voice(0.0), 1.2), None);
        assert_eq!(book.identify("a", &voice(0.0), 2.0), Some(1));
        assert_eq!(book.identify("a", &voice(90.0), 1.2), None);
        assert_eq!(book.identify("a", &voice(5.0), 1.2), Some(1));
        assert!(!VoiceBook::worth_checking(0.8));
    }

    #[test]
    fn numbers_start_over_in_another_instance() {
        let mut book = VoiceBook::default();
        book.identify("a", &voice(0.0), 3.0);
        assert_eq!(book.identify("a", &voice(90.0), 3.0), Some(2));
        assert_eq!(book.identify("b", &voice(90.0), 3.0), Some(1));
    }
}
