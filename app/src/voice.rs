//! Microphone capture with cpal. Audio stays in memory and is dropped after
//! transcription. No audio file is written to disk.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample, SampleFormat, SizedSample};
use greenroom_core::voice::AudioClip;
use std::sync::{Arc, Mutex};

pub struct Recorder {
    stream: cpal::Stream,
    samples: Arc<Mutex<Vec<f32>>>,
    sample_rate: u32,
}

impl Recorder {
    /// Start recording from the default input device (mono, device rate).
    pub fn start() -> Result<Self, String> {
        let host = cpal::default_host();
        let device = host.default_input_device().ok_or_else(|| {
            "No microphone was found. Connect a microphone, check the system privacy settings, and try again."
                .to_string()
        })?;
        let config = device.default_input_config().map_err(|e| {
            format!(
                "The microphone could not be opened. Check the system microphone permission for GreenRoom. Details: {e}"
            )
        })?;
        let sample_rate = config.sample_rate();
        let channels = config.channels() as usize;
        let samples: Arc<Mutex<Vec<f32>>> = Arc::new(Mutex::new(Vec::new()));
        let err_fn = |err| eprintln!("GreenRoom audio error: {err}");
        let stream = match config.sample_format() {
            SampleFormat::F32 => build_stream::<f32>(&device, &config, channels, &samples, err_fn),
            SampleFormat::I16 => build_stream::<i16>(&device, &config, channels, &samples, err_fn),
            SampleFormat::I32 => build_stream::<i32>(&device, &config, channels, &samples, err_fn),
            SampleFormat::I8 => build_stream::<i8>(&device, &config, channels, &samples, err_fn),
            SampleFormat::U16 => build_stream::<u16>(&device, &config, channels, &samples, err_fn),
            SampleFormat::U8 => build_stream::<u8>(&device, &config, channels, &samples, err_fn),
            other => Err(format!("Unsupported microphone sample format: {other}")),
        }?;
        stream.play().map_err(|e| {
            format!(
                "The microphone could not start. Check the system microphone permission for GreenRoom. Details: {e}"
            )
        })?;
        Ok(Self {
            stream,
            samples,
            sample_rate,
        })
    }

    /// Stop recording and return the clip in memory. The stream is dropped.
    pub fn stop(self) -> AudioClip {
        drop(self.stream);
        let samples = self
            .samples
            .lock()
            .map(|mut s| std::mem::take(&mut *s))
            .unwrap_or_default();
        AudioClip {
            sample_rate: self.sample_rate,
            samples,
        }
    }
}

fn build_stream<T>(
    device: &cpal::Device,
    config: &cpal::SupportedStreamConfig,
    channels: usize,
    samples: &Arc<Mutex<Vec<f32>>>,
    err_fn: impl FnMut(cpal::Error) + Send + 'static,
) -> Result<cpal::Stream, String>
where
    T: SizedSample + Send + 'static,
    f32: FromSample<T>,
{
    let sink = samples.clone();
    let channels = channels.max(1);
    device
        .build_input_stream(
            (*config).into(),
            move |data: &[T], _: &cpal::InputCallbackInfo| {
                if let Ok(mut guard) = sink.lock() {
                    for frame in data.chunks(channels) {
                        let sum: f32 = frame
                            .iter()
                            .map(|s| f32::from_sample(*s))
                            .sum();
                        guard.push(sum / frame.len() as f32);
                    }
                }
            },
            err_fn,
            None,
        )
        .map_err(|e| {
            format!(
                "The microphone could not start. Check the system microphone permission for GreenRoom. Details: {e}"
            )
        })
}
