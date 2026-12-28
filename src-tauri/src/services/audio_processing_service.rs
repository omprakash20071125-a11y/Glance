use std::fmt;

use rubato::audioadapter_buffers::direct::InterleavedSlice;
use rubato::{Fft, FixedSync, Resampler};

use super::audio_service::AudioBuffer;

#[allow(dead_code)]
pub const TARGET_SAMPLE_RATE: u32 = 16_000;
#[allow(dead_code)]
const RESAMPLER_CHUNK_SIZE: usize = 1024;

/// Audio ready for local speech recognition.
///
/// Samples are mono, interleaved f32, and sampled at 16 kHz.
#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq)]
pub struct ProcessedAudio {
    pub samples: Vec<f32>,
    pub sample_rate: u32,
}

#[allow(dead_code)]
impl ProcessedAudio {
    pub fn frames(&self) -> usize {
        self.samples.len()
    }
}

#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AudioProcessingError {
    InvalidMetadata(String),
    InvalidSamples(String),
    Resampling(String),
}

impl fmt::Display for AudioProcessingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMetadata(message) => {
                write!(f, "Invalid audio metadata: {message}")
            }
            Self::InvalidSamples(message) => {
                write!(f, "Invalid audio samples: {message}")
            }
            Self::Resampling(message) => {
                write!(f, "Audio resampling failed: {message}")
            }
        }
    }
}

impl std::error::Error for AudioProcessingError {}

/// Converts captured audio into mono 16 kHz f32 audio.
#[allow(dead_code)]
pub struct AudioProcessingService;

#[allow(dead_code)]
impl AudioProcessingService {
    pub fn new() -> Self {
        Self
    }

    /// Validates, downmixes, and resamples a captured audio buffer.
    pub fn process(&self, input: &AudioBuffer) -> Result<ProcessedAudio, AudioProcessingError> {
        Self::validate_input(input)?;

        let mono_samples = Self::downmix_to_mono(input);

        let samples = if input.sample_rate == TARGET_SAMPLE_RATE {
            mono_samples
        } else {
            Self::resample(&mono_samples, input.sample_rate, TARGET_SAMPLE_RATE)?
        };

        Self::validate_output(&samples)?;

        Ok(ProcessedAudio {
            samples,
            sample_rate: TARGET_SAMPLE_RATE,
        })
    }

    fn validate_input(input: &AudioBuffer) -> Result<(), AudioProcessingError> {
        if input.channels == 0 {
            return Err(AudioProcessingError::InvalidMetadata(
                "Channel count must be greater than zero.".into(),
            ));
        }

        if input.sample_rate == 0 {
            return Err(AudioProcessingError::InvalidMetadata(
                "Sample rate must be greater than zero.".into(),
            ));
        }

        if input.frames == 0 || input.samples.is_empty() {
            return Err(AudioProcessingError::InvalidSamples(
                "Audio buffer is empty.".into(),
            ));
        }

        let expected_samples = input
            .frames
            .checked_mul(usize::from(input.channels))
            .ok_or_else(|| {
                AudioProcessingError::InvalidMetadata("Audio buffer dimensions overflow.".into())
            })?;

        if input.samples.len() != expected_samples {
            return Err(AudioProcessingError::InvalidMetadata(format!(
                "Expected {expected_samples} samples for {} frames and {} channels, found {}.",
                input.frames,
                input.channels,
                input.samples.len()
            )));
        }

        if input.samples.iter().any(|sample| !sample.is_finite()) {
            return Err(AudioProcessingError::InvalidSamples(
                "Audio contains NaN or infinite samples.".into(),
            ));
        }

        Ok(())
    }

    /// Averages all channels in each frame.
    ///
    /// For stereo: mono = (left + right) / 2.
    /// This applies the same strategy to inputs with more channels.
    fn downmix_to_mono(input: &AudioBuffer) -> Vec<f32> {
        let channels = usize::from(input.channels);

        input
            .samples
            .chunks_exact(channels)
            .map(|frame| {
                let sum: f64 = frame.iter().map(|sample| f64::from(*sample)).sum();
                (sum / channels as f64) as f32
            })
            .collect()
    }

    fn resample(
        input: &[f32],
        input_sample_rate: u32,
        output_sample_rate: u32,
    ) -> Result<Vec<f32>, AudioProcessingError> {
        let input_frames = input.len();

        let input_adapter = InterleavedSlice::new(input, 1, input_frames).map_err(|error| {
            AudioProcessingError::Resampling(format!(
                "Could not construct input audio adapter: {error}"
            ))
        })?;

        let input_rate = usize::try_from(input_sample_rate).map_err(|_| {
            AudioProcessingError::Resampling("Input sample rate cannot be represented.".into())
        })?;

        let output_rate = usize::try_from(output_sample_rate).map_err(|_| {
            AudioProcessingError::Resampling("Output sample rate cannot be represented.".into())
        })?;

        let mut resampler = Fft::<f32>::new(
            input_rate,
            output_rate,
            RESAMPLER_CHUNK_SIZE,
            1,
            FixedSync::Both,
        )
        .map_err(|error| {
            AudioProcessingError::Resampling(format!("Could not initialize resampler: {error}"))
        })?;

        let output = resampler
            .process_all(&input_adapter, input_frames, None)
            .map_err(|error| {
                AudioProcessingError::Resampling(format!("Could not resample audio: {error}"))
            })?;

        Ok(output.take_data())
    }

    fn validate_output(samples: &[f32]) -> Result<(), AudioProcessingError> {
        if samples.is_empty() {
            return Err(AudioProcessingError::InvalidSamples(
                "Processed audio is empty.".into(),
            ));
        }

        if samples.iter().any(|sample| !sample.is_finite()) {
            return Err(AudioProcessingError::InvalidSamples(
                "Processed audio contains NaN or infinite samples.".into(),
            ));
        }

        Ok(())
    }
}

impl Default for AudioProcessingService {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_audio(
        samples: Vec<f32>,
        frames: usize,
        channels: u16,
        sample_rate: u32,
    ) -> AudioBuffer {
        AudioBuffer {
            frames,
            channels,
            sample_rate,
            samples,
        }
    }

    #[test]
    fn mono_input_is_preserved_when_already_16khz() {
        let service = AudioProcessingService::new();
        let input = make_audio(vec![0.1, 0.2, -0.3, 0.4], 4, 1, 16_000);

        let output = service.process(&input).unwrap();

        assert_eq!(output.sample_rate, 16_000);
        assert_eq!(output.samples, input.samples);
        assert_eq!(output.frames(), 4);
    }

    #[test]
    fn stereo_input_is_downmixed_to_mono() {
        let service = AudioProcessingService::new();

        let input = make_audio(vec![1.0, 0.0, 0.5, -0.5, -1.0, 1.0], 3, 2, 16_000);

        let output = service.process(&input).unwrap();

        assert_eq!(output.samples, vec![0.5, 0.0, 0.0]);
        assert_eq!(output.frames(), 3);
    }

    #[test]
    fn multichannel_input_is_downmixed_to_mono() {
        let service = AudioProcessingService::new();

        let input = make_audio(vec![1.0, 0.5, 0.0, -1.0, -0.5, 0.0], 2, 3, 16_000);

        let output = service.process(&input).unwrap();

        assert_eq!(output.samples, vec![0.5, -0.5]);
    }

    #[test]
    fn resamples_44100_hz_to_16000_hz() {
        let service = AudioProcessingService::new();

        let sample_rate = 44_100;
        let frames = sample_rate as usize;

        let samples: Vec<f32> = (0..frames)
            .map(|index| {
                let time = index as f32 / sample_rate as f32;
                (2.0 * std::f32::consts::PI * 440.0 * time).sin()
            })
            .collect();

        let input = make_audio(samples, frames, 1, sample_rate);

        let output = service.process(&input).unwrap();

        assert_eq!(output.sample_rate, TARGET_SAMPLE_RATE);
        assert_eq!(output.samples.len(), TARGET_SAMPLE_RATE as usize);
        assert!(output.samples.iter().all(|sample| sample.is_finite()));
    }

    #[test]
    fn resamples_48000_hz_to_16000_hz() {
        let service = AudioProcessingService::new();

        let sample_rate = 48_000;
        let frames = sample_rate as usize;

        let input = make_audio(vec![0.25; frames], frames, 1, sample_rate);

        let output = service.process(&input).unwrap();

        assert_eq!(output.sample_rate, TARGET_SAMPLE_RATE);
        assert_eq!(output.samples.len(), TARGET_SAMPLE_RATE as usize);
    }

    #[test]
    fn handles_short_audio_buffers() {
        let service = AudioProcessingService::new();

        let input = make_audio(vec![0.1, 0.2, 0.3, 0.4, 0.5], 5, 1, 44_100);

        let output = service.process(&input).unwrap();

        assert!(!output.samples.is_empty());
        assert_eq!(output.sample_rate, TARGET_SAMPLE_RATE);
        assert!(output.samples.iter().all(|sample| sample.is_finite()));
    }

    #[test]
    fn rejects_empty_audio() {
        let service = AudioProcessingService::new();
        let input = make_audio(Vec::new(), 0, 1, 44_100);

        assert!(matches!(
            service.process(&input),
            Err(AudioProcessingError::InvalidSamples(_))
        ));
    }

    #[test]
    fn rejects_zero_channels() {
        let service = AudioProcessingService::new();
        let input = make_audio(vec![0.1], 1, 0, 44_100);

        assert!(matches!(
            service.process(&input),
            Err(AudioProcessingError::InvalidMetadata(_))
        ));
    }

    #[test]
    fn rejects_zero_sample_rate() {
        let service = AudioProcessingService::new();
        let input = make_audio(vec![0.1], 1, 1, 0);

        assert!(matches!(
            service.process(&input),
            Err(AudioProcessingError::InvalidMetadata(_))
        ));
    }

    #[test]
    fn rejects_inconsistent_frame_count() {
        let service = AudioProcessingService::new();
        let input = make_audio(vec![0.1, 0.2], 1, 1, 44_100);

        assert!(matches!(
            service.process(&input),
            Err(AudioProcessingError::InvalidMetadata(_))
        ));
    }

    #[test]
    fn rejects_nan_samples() {
        let service = AudioProcessingService::new();
        let input = make_audio(vec![0.1, f32::NAN], 2, 1, 16_000);

        assert!(matches!(
            service.process(&input),
            Err(AudioProcessingError::InvalidSamples(_))
        ));
    }

    #[test]
    fn rejects_infinite_samples() {
        let service = AudioProcessingService::new();
        let input = make_audio(vec![0.1, f32::INFINITY], 2, 1, 16_000);

        assert!(matches!(
            service.process(&input),
            Err(AudioProcessingError::InvalidSamples(_))
        ));
    }

    #[test]
    fn preserves_silence() {
        let service = AudioProcessingService::new();
        let input = make_audio(vec![0.0; 160], 160, 1, 16_000);

        let output = service.process(&input).unwrap();

        assert!(output.samples.iter().all(|sample| *sample == 0.0));
    }
}
