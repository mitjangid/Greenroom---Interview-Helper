//! Voice input helpers: in-memory audio clip, WAV encoding, silence and
//! length checks, model file checks, and optional local Whisper transcription.
//! Audio is never written to disk.

use std::path::{Path, PathBuf};

pub const MIN_CLIP_MS: u64 = 600;
pub const SILENCE_RMS_THRESHOLD: f32 = 0.004;
pub const WHISPER_MODEL_NOTE: &str =
    "Whisper tiny model: about 75 MB (ggml-tiny.bin). Base model: about 142 MB (ggml-base.bin).";

/// Mono audio kept in memory only.
#[derive(Debug, Clone, PartialEq)]
pub struct AudioClip {
    pub sample_rate: u32,
    pub samples: Vec<f32>,
}

impl AudioClip {
    pub fn duration_ms(&self) -> u64 {
        if self.sample_rate == 0 {
            0
        } else {
            (self.samples.len() as u64 * 1000) / self.sample_rate as u64
        }
    }

    pub fn rms(&self) -> f32 {
        if self.samples.is_empty() {
            return 0.0;
        }
        let sum: f32 = self.samples.iter().map(|s| s * s).sum();
        (sum / self.samples.len() as f32).sqrt()
    }

    pub fn is_silent(&self) -> bool {
        self.rms() < SILENCE_RMS_THRESHOLD
    }

    pub fn is_too_short(&self) -> bool {
        self.duration_ms() < MIN_CLIP_MS
    }

    /// Check the clip before transcription. Returns a clear message for a
    /// short or silent clip.
    pub fn validate(&self) -> Result<(), String> {
        if self.samples.is_empty() || self.is_too_short() {
            return Err(
                "The clip is too short. Hold the button and speak, then try again.".to_string(),
            );
        }
        if self.is_silent() {
            return Err("No speech was detected. Check your microphone and try again.".to_string());
        }
        Ok(())
    }

    /// 16-bit PCM mono WAV bytes, in memory only.
    pub fn to_wav_bytes(&self) -> Vec<u8> {
        encode_wav(self.sample_rate, &self.samples)
    }
}

/// Encode mono f32 samples as a 16-bit PCM WAV file in memory.
pub fn encode_wav(sample_rate: u32, samples: &[f32]) -> Vec<u8> {
    let data_len = samples.len() * 2;
    let mut out = Vec::with_capacity(44 + data_len);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&((36 + data_len) as u32).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&(sample_rate * 2).to_le_bytes()); // byte rate
    out.extend_from_slice(&2u16.to_le_bytes()); // block align
    out.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    out.extend_from_slice(b"data");
    out.extend_from_slice(&(data_len as u32).to_le_bytes());
    for &sample in samples {
        let clamped = sample.clamp(-1.0, 1.0);
        let value = (clamped * i16::MAX as f32).round() as i16;
        out.extend_from_slice(&value.to_le_bytes());
    }
    out
}

/// Check the Whisper model path from Settings. Gives a clear error with the
/// expected file name and size when it is missing.
pub fn check_model_file(path: Option<&str>) -> Result<PathBuf, String> {
    let Some(raw) = path.map(str::trim).filter(|p| !p.is_empty()) else {
        return Err(format!(
            "No Whisper model file is set. Open Settings and set the path to a ggml model file, for example ggml-tiny.bin. {WHISPER_MODEL_NOTE}"
        ));
    };
    let path = PathBuf::from(raw);
    if !path.is_file() {
        return Err(format!(
            "The Whisper model file was not found at: {raw}. Download ggml-tiny.bin and set the path in Settings. {WHISPER_MODEL_NOTE}"
        ));
    }
    let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    if size < 1_000_000 {
        return Err(format!(
            "The Whisper model file looks too small: {raw}. Use a real ggml model file. {WHISPER_MODEL_NOTE}"
        ));
    }
    Ok(path)
}

/// Transcribe an in-memory clip with a local Whisper model.
/// The default build returns a clear message: local speech-to-text needs the
/// optional `whisper` feature (whisper-rs). No audio leaves the machine.
pub fn transcribe_clip(
    clip: &AudioClip,
    model_path: &Path,
    language: &str,
) -> Result<String, String> {
    clip.validate()?;
    transcribe_validated(clip, model_path, language)
}

#[cfg(feature = "whisper")]
fn transcribe_validated(
    clip: &AudioClip,
    model_path: &Path,
    language: &str,
) -> Result<String, String> {
    use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};
    let path_str = model_path
        .to_str()
        .ok_or_else(|| "The Whisper model path is not valid text.".to_string())?;
    let ctx = WhisperContext::new_with_params(path_str, WhisperContextParameters::default())
        .map_err(|e| format!("The Whisper model could not be loaded: {e}"))?;
    let mut state = ctx
        .create_state()
        .map_err(|e| format!("The Whisper model could not start: {e}"))?;
    let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
    let lang = language.trim();
    if !lang.is_empty() {
        params.set_language(Some(lang));
    }
    params.set_print_special(false);
    params.set_print_progress(false);
    params.set_print_realtime(false);
    params.set_print_timestamps(false);
    let mut samples = clip.samples.clone();
    if clip.sample_rate != 16_000 {
        samples = resample_linear(&samples, clip.sample_rate, 16_000);
    }
    state
        .full(params, &samples)
        .map_err(|e| format!("Transcription failed: {e}"))?;
    let mut text = String::new();
    for i in 0..state.full_n_segments() {
        if let Some(segment) = state.get_segment(i) {
            if let Ok(part) = segment.to_str_lossy() {
                text.push_str(&part);
            }
        }
    }
    let text = text.trim().to_string();
    if text.is_empty() {
        Err("No speech was detected. Check your microphone and try again.".to_string())
    } else {
        Ok(text)
    }
}

#[cfg(not(feature = "whisper"))]
fn transcribe_validated(
    _clip: &AudioClip,
    _model_path: &Path,
    _language: &str,
) -> Result<String, String> {
    Err(
        "This build does not include local speech-to-text. Rebuild with --features whisper and set a Whisper model file in Settings."
            .to_string(),
    )
}

/// Simple linear resample to 16 kHz for Whisper.
pub fn resample_linear(samples: &[f32], from_rate: u32, to_rate: u32) -> Vec<f32> {
    if from_rate == 0 || to_rate == 0 || samples.is_empty() || from_rate == to_rate {
        return samples.to_vec();
    }
    let ratio = from_rate as f64 / to_rate as f64;
    let out_len = ((samples.len() as f64) / ratio).floor() as usize;
    let mut out = Vec::with_capacity(out_len);
    for i in 0..out_len {
        let pos = i as f64 * ratio;
        let idx = pos.floor() as usize;
        let frac = (pos - idx as f64) as f32;
        let a = samples.get(idx).copied().unwrap_or(0.0);
        let b = samples.get(idx + 1).copied().unwrap_or(a);
        out.push(a + (b - a) * frac);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(rate: u32, ms: u64, amp: f32) -> AudioClip {
        let n = (rate as u64 * ms / 1000) as usize;
        AudioClip {
            sample_rate: rate,
            samples: (0..n).map(|i| (i as f32 * 0.1).sin() * amp).collect(),
        }
    }

    #[test]
    fn short_and_silent_clips_are_rejected() {
        let short = tone(16_000, 200, 0.5);
        assert!(short.is_too_short());
        assert!(short.validate().unwrap_err().contains("too short"));
        let silent = AudioClip {
            sample_rate: 16_000,
            samples: vec![0.0; 16_000],
        };
        assert!(silent.is_silent());
        assert!(silent.validate().unwrap_err().contains("No speech"));
        let empty = AudioClip {
            sample_rate: 16_000,
            samples: vec![],
        };
        assert!(empty.validate().is_err());
        let good = tone(16_000, 1200, 0.5);
        assert!(good.validate().is_ok());
        assert_eq!(good.duration_ms(), 1200);
    }

    #[test]
    fn wav_is_valid_riff_in_memory() {
        let clip = tone(16_000, 100, 0.25);
        let wav = clip.to_wav_bytes();
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        assert_eq!(&wav[12..16], b"fmt ");
        assert_eq!(&wav[36..40], b"data");
        assert_eq!(wav.len(), 44 + clip.samples.len() * 2);
        let data_len = u32::from_le_bytes([wav[40], wav[41], wav[42], wav[43]]) as usize;
        assert_eq!(data_len, clip.samples.len() * 2);
    }

    #[test]
    fn model_file_errors_are_clear() {
        let err = check_model_file(None).unwrap_err();
        assert!(err.contains("No Whisper model file is set"));
        assert!(err.contains("ggml-tiny.bin"));
        assert!(err.contains("75 MB"));
        let err = check_model_file(Some("Z:/definitely/missing/ggml-tiny.bin")).unwrap_err();
        assert!(err.contains("was not found"));
        assert!(err.contains("ggml-tiny.bin"));
    }

    #[test]
    fn resample_changes_length() {
        let clip = tone(48_000, 100, 0.5);
        let out = resample_linear(&clip.samples, 48_000, 16_000);
        assert!((out.len() as i64 - clip.samples.len() as i64 / 3).abs() <= 2);
        assert_eq!(
            resample_linear(&clip.samples, 16_000, 16_000).len(),
            clip.samples.len()
        );
    }

    #[test]
    fn default_build_reports_missing_whisper_feature() {
        let clip = tone(16_000, 1000, 0.5);
        let result = transcribe_clip(&clip, Path::new("model.bin"), "en");
        #[cfg(not(feature = "whisper"))]
        assert!(result
            .unwrap_err()
            .contains("does not include local speech-to-text"));
        #[cfg(feature = "whisper")]
        let _ = result;
    }
}
