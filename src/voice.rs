//! Dictation: this computer's microphone, and the WAV Andrew hears.
//!
//! WHY (Father, 12 Dec 2026: "Handy my desktop stt app cant paste into the
//! chat box or any other editable boxes"): his dictation app pastes by
//! simulating Ctrl+V, and the window does not take it, so the words never
//! arrive. Talking straight into AndruIDE takes the clipboard out of the
//! path: the microphone records here, and Andrew — whose `/chat` already
//! accepts `wav_b64` and transcribes it (the web UI's mic rides the same
//! field) — turns the sound into the turn.
//!
//! The recording is 16 kHz mono 16-bit PCM, the shape faster-whisper wants
//! and the smallest one worth sending. Whatever the device gives (48 kHz
//! stereo is normal) is downmixed and resampled here, once.

use std::sync::{Arc, Mutex};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

/// The rate Andrew's speech-to-text is happiest with.
const TARGET_RATE: u32 = 16_000;

/// An open microphone. It captures from `start` until it is dropped, so the
/// UI holds it for as long as the recording lasts and drops it to stop.
///
/// WHY it lives in the caller's hands rather than a background thread: cpal's
/// stream is not `Send` on every platform, and the window's own thread is the
/// one that started it.
pub struct Mic {
    stream: cpal::Stream,
    samples: Arc<Mutex<Vec<f32>>>,
    rate: u32,
    channels: u16,
}

impl Mic {
    /// Opens the default microphone and starts capturing.
    pub fn start() -> Result<Mic, String> {
        let host = cpal::default_host();
        let device = host
            .default_input_device()
            .ok_or("No microphone was found on this computer.")?;
        let supported = device
            .default_input_config()
            .map_err(|e| format!("The microphone would not give its settings: {e}"))?;
        let rate = supported.sample_rate().0;
        let channels = supported.channels();
        let config: cpal::StreamConfig = supported.clone().into();
        let samples = Arc::new(Mutex::new(Vec::<f32>::new()));
        let sink = samples.clone();
        let on_error = |e: cpal::StreamError| tracing::warn!("the microphone stopped: {e}");
        let stream = match supported.sample_format() {
            cpal::SampleFormat::F32 => device.build_input_stream(
                &config,
                move |data: &[f32], _: &_| push(&sink, data.iter().copied()),
                on_error,
                None,
            ),
            cpal::SampleFormat::I16 => device.build_input_stream(
                &config,
                move |data: &[i16], _: &_| push(&sink, data.iter().map(|s| *s as f32 / 32768.0)),
                on_error,
                None,
            ),
            cpal::SampleFormat::U16 => device.build_input_stream(
                &config,
                move |data: &[u16], _: &_| push(&sink, data.iter().map(|s| (*s as f32 - 32768.0) / 32768.0)),
                on_error,
                None,
            ),
            other => {
                return Err(format!(
                    "This microphone speaks {other:?}, which AndruIDE does not record yet."
                ))
            }
        }
        .map_err(|e| format!("The microphone would not open: {e}"))?;
        stream
            .play()
            .map_err(|e| format!("The microphone would not start: {e}"))?;
        Ok(Mic { stream, samples, rate, channels })
    }

    /// How many seconds have been captured so far (the composer says so while
    /// Father talks).
    pub fn seconds(&self) -> f32 {
        let frames = self.samples.lock().map(|s| s.len()).unwrap_or(0);
        frames as f32 / (self.rate as f32 * self.channels.max(1) as f32)
    }

    /// Stops the microphone and gives the WAV to send.
    pub fn stop(self) -> Result<Vec<u8>, String> {
        let Mic { stream, samples, rate, channels } = self;
        drop(stream);
        let raw = samples
            .lock()
            .map(|s| s.clone())
            .map_err(|_| "The recording was lost.".to_string())?;
        if raw.is_empty() {
            return Err("The microphone gave no sound. Is it muted, or the wrong device?".into());
        }
        let mono = downmix(&raw, channels);
        let at_rate = resample(&mono, rate, TARGET_RATE);
        if at_rate.is_empty() {
            return Err("The recording was too short to send.".into());
        }
        Ok(wav_16k(&at_rate))
    }
}

/// Appends what the device handed us, so `stop` can take it all.
fn push(sink: &Arc<Mutex<Vec<f32>>>, data: impl Iterator<Item = f32>) {
    if let Ok(mut s) = sink.lock() {
        // A long recording is still one turn: keep a ceiling of five minutes
        // so a forgotten microphone cannot eat the machine's memory.
        if s.len() < TARGET_RATE as usize * 5 * 64 {
            s.extend(data);
        }
    }
}

/// Every channel's mean, so a stereo device gives one track.
fn downmix(samples: &[f32], channels: u16) -> Vec<f32> {
    let channels = channels.max(1) as usize;
    if channels == 1 {
        return samples.to_vec();
    }
    samples
        .chunks(channels)
        .map(|frame| frame.iter().sum::<f32>() / frame.len() as f32)
        .collect()
}

/// Linear resampling to `to` Hz. Speech does not need better than this, and it
/// keeps the send small (a minute at 48 kHz stereo is 11 MB raw).
fn resample(samples: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == 0 || samples.is_empty() {
        return Vec::new();
    }
    if from == to {
        return samples.to_vec();
    }
    let ratio = from as f64 / to as f64;
    let out_len = ((samples.len() as f64) / ratio).floor() as usize;
    let mut out = Vec::with_capacity(out_len);
    for i in 0..out_len {
        let at = i as f64 * ratio;
        let low = at.floor() as usize;
        let high = (low + 1).min(samples.len() - 1);
        let t = (at - low as f64) as f32;
        out.push(samples[low] * (1.0 - t) + samples[high] * t);
    }
    out
}

/// A 44-byte RIFF header and the samples as 16-bit little-endian mono.
fn wav_16k(samples: &[f32]) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes()); // fmt chunk size
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&TARGET_RATE.to_le_bytes());
    out.extend_from_slice(&(TARGET_RATE * 2).to_le_bytes()); // bytes per second
    out.extend_from_slice(&2u16.to_le_bytes()); // bytes per frame
    out.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        let clamped = s.clamp(-1.0, 1.0);
        out.extend_from_slice(&((clamped * 32767.0) as i16).to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stereo_is_averaged_into_one_track() {
        let stereo = [0.5f32, -0.5, 1.0, 0.0];
        assert_eq!(downmix(&stereo, 2), vec![0.0, 0.5]);
        assert_eq!(downmix(&stereo, 1), stereo.to_vec(), "mono passes through");
    }

    #[test]
    fn forty_eight_kilohertz_lands_at_sixteen_and_keeps_its_length() {
        let at48k: Vec<f32> = (0..48_000).map(|i| (i as f32 / 48_000.0).sin()).collect();
        let at16k = resample(&at48k, 48_000, 16_000);
        assert_eq!(at16k.len(), 16_000, "one second stays one second");
        // Sample 8000 of the 16 kHz copy is sample 24000 of the source.
        let want = (24_000f32 / 48_000.0).sin();
        assert!((at16k[8000] - want).abs() < 0.01, "the wave keeps its shape: {} vs {want}", at16k[8000]);
    }

    #[test]
    fn the_wav_is_the_shape_whisper_expects() {
        let wav = wav_16k(&[0.0, 0.5, -0.5]);
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        assert_eq!(u32::from_le_bytes([wav[24], wav[25], wav[26], wav[27]]), 16_000);
        assert_eq!(u16::from_le_bytes([wav[22], wav[23]]), 1, "mono");
        assert_eq!(wav.len(), 44 + 6, "header plus three samples");
        assert_eq!(u32::from_le_bytes([wav[40], wav[41], wav[42], wav[43]]), 6);
    }
}
