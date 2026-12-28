use std::fmt;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, AtomicUsize, Ordering},
};
use std::thread;
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

const CALLBACK_DRAIN_TIMEOUT: Duration = Duration::from_millis(200);

#[derive(Debug, Clone, Copy)]
pub struct RecordingPolicy {
    pub max_duration_secs: u64,
}

#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq)]
pub struct AudioBuffer {
    pub frames: usize,
    pub channels: u16,
    pub sample_rate: u32,
    #[allow(dead_code)]
    pub samples: Vec<f32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(dead_code)]
pub enum RecordingState {
    Idle,
    Recording,
    Stopped,
    #[allow(dead_code)]
    Error(String),
}

#[derive(Debug)]
pub enum AudioServiceError {
    ConflictingOperation(String),
    Internal(String),
}

impl fmt::Display for AudioServiceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ConflictingOperation(message) => {
                write!(f, "Conflicting operation: {message}")
            }
            Self::Internal(message) => write!(f, "Internal error: {message}"),
        }
    }
}

impl std::error::Error for AudioServiceError {}

pub trait AudioCaptureBackend: Send + Sync {
    fn start(&mut self) -> Result<(), AudioServiceError>;
    fn stop(&mut self) -> Result<AudioBuffer, AudioServiceError>;
    fn reset(&mut self) -> Result<(), AudioServiceError>;
}

// -----------------------------------------------------------------------------
// Fake backend for deterministic tests
// -----------------------------------------------------------------------------

pub struct FakeCaptureBackend {
    buffer: AudioBuffer,
}

#[allow(dead_code)]
impl FakeCaptureBackend {
    pub fn new() -> Self {
        Self {
            buffer: empty_audio_buffer(1, 44_100),
        }
    }
}

impl Default for FakeCaptureBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl AudioCaptureBackend for FakeCaptureBackend {
    fn start(&mut self) -> Result<(), AudioServiceError> {
        self.buffer = AudioBuffer {
            frames: 10,
            channels: 1,
            sample_rate: 44_100,
            samples: vec![0.0; 10],
        };

        Ok(())
    }

    fn stop(&mut self) -> Result<AudioBuffer, AudioServiceError> {
        Ok(std::mem::replace(
            &mut self.buffer,
            empty_audio_buffer(1, 44_100),
        ))
    }

    fn reset(&mut self) -> Result<(), AudioServiceError> {
        self.buffer = empty_audio_buffer(1, 44_100);
        Ok(())
    }
}

#[allow(dead_code)]
fn empty_audio_buffer(channels: u16, sample_rate: u32) -> AudioBuffer {
    AudioBuffer {
        frames: 0,
        channels,
        sample_rate,
        samples: Vec::new(),
    }
}

// -----------------------------------------------------------------------------
// Per-recording shared state
// -----------------------------------------------------------------------------

struct RecordingSharedState {
    samples: Mutex<Vec<f32>>,
    recording_enabled: AtomicBool,
    in_flight: AtomicUsize,
    has_error: AtomicBool,
    channels: u16,
    sample_rate: u32,
    max_samples: usize,
}

struct CallbackGuard {
    state: Arc<RecordingSharedState>,
}

impl CallbackGuard {
    fn new(state: Arc<RecordingSharedState>) -> Self {
        state.in_flight.fetch_add(1, Ordering::SeqCst);
        Self { state }
    }
}

impl Drop for CallbackGuard {
    fn drop(&mut self) {
        self.state.in_flight.fetch_sub(1, Ordering::SeqCst);
    }
}

fn record_f32_samples(state: &Arc<RecordingSharedState>, data: &[f32]) {
    let _guard = CallbackGuard::new(state.clone());

    if !state.recording_enabled.load(Ordering::SeqCst) {
        return;
    }

    let Ok(mut samples) = state.samples.try_lock() else {
        // Never block the audio callback waiting for the buffer mutex.
        return;
    };

    let channels = usize::from(state.channels);

    if channels == 0 || samples.len() >= state.max_samples {
        return;
    }

    let available = state.max_samples - samples.len();
    let write_len = data.len().min(available);
    let complete_samples = write_len - (write_len % channels);

    if complete_samples > 0 {
        samples.extend_from_slice(&data[..complete_samples]);
    }
}

fn record_i16_samples(state: &Arc<RecordingSharedState>, data: &[i16]) {
    let _guard = CallbackGuard::new(state.clone());

    if !state.recording_enabled.load(Ordering::SeqCst) {
        return;
    }

    let Ok(mut samples) = state.samples.try_lock() else {
        return;
    };

    let channels = usize::from(state.channels);

    if channels == 0 || samples.len() >= state.max_samples {
        return;
    }

    let available = state.max_samples - samples.len();
    let write_len = data.len().min(available);
    let complete_samples = write_len - (write_len % channels);

    for sample in &data[..complete_samples] {
        samples.push(f32::from(*sample) / 32_768.0);
    }
}

fn wait_for_callbacks(state: &RecordingSharedState) -> Result<(), AudioServiceError> {
    let start = Instant::now();

    while state.in_flight.load(Ordering::SeqCst) > 0 {
        if start.elapsed() >= CALLBACK_DRAIN_TIMEOUT {
            return Err(AudioServiceError::Internal(
                "Audio callback drain timed out.".into(),
            ));
        }

        thread::sleep(Duration::from_micros(100));
    }

    Ok(())
}

fn compute_max_samples(
    duration_secs: u64,
    sample_rate: u32,
    channels: u16,
) -> Result<usize, AudioServiceError> {
    if duration_secs == 0 || sample_rate == 0 || channels == 0 {
        return Err(AudioServiceError::Internal(
            "Invalid recording duration or audio configuration.".into(),
        ));
    }

    let samples = u128::from(duration_secs)
        .checked_mul(u128::from(sample_rate))
        .and_then(|value| value.checked_mul(u128::from(channels)))
        .ok_or_else(|| AudioServiceError::Internal("Audio buffer capacity overflow.".into()))?;

    usize::try_from(samples)
        .map_err(|_| AudioServiceError::Internal("Audio buffer capacity is too large.".into()))
}

// -----------------------------------------------------------------------------
// CPAL backend
// -----------------------------------------------------------------------------

pub struct CpalCaptureBackend {
    max_duration_secs: u64,
    stream: Mutex<Option<cpal::Stream>>,
    recording: Mutex<Option<Arc<RecordingSharedState>>>,
}

impl CpalCaptureBackend {
    /// Creates the backend without opening a microphone.
    /// Device discovery happens when start() is called.
    pub fn new(max_duration_secs: u64) -> Result<Self, AudioServiceError> {
        if max_duration_secs == 0 {
            return Err(AudioServiceError::Internal(
                "Maximum recording duration must be greater than zero.".into(),
            ));
        }

        Ok(Self {
            max_duration_secs,
            stream: Mutex::new(None),
            recording: Mutex::new(None),
        })
    }

    fn select_input_config(
        device: &cpal::Device,
    ) -> Result<cpal::SupportedStreamConfig, AudioServiceError> {
        let configs = device.supported_input_configs().map_err(|error| {
            AudioServiceError::Internal(format!(
                "Could not discover microphone configurations: {error}"
            ))
        })?;

        let mut compatible: Vec<_> = configs
            .filter(|config| {
                config.channels() > 0
                    && matches!(
                        config.sample_format(),
                        cpal::SampleFormat::F32 | cpal::SampleFormat::I16
                    )
            })
            .collect();

        // Prefer mono input, then the smallest channel count.
        // Prefer F32 when channel counts are equal.
        compatible.sort_by_key(|config| {
            (
                if config.channels() == 1 { 0 } else { 1 },
                config.channels(),
                if config.sample_format() == cpal::SampleFormat::F32 {
                    0
                } else {
                    1
                },
            )
        });

        let range = compatible.into_iter().next().ok_or_else(|| {
            AudioServiceError::Internal(
                "No compatible microphone input format (F32 or I16).".into(),
            )
        })?;

        let min_rate = range.min_sample_rate();
        let max_rate = range.max_sample_rate();

        let sample_rate = if (min_rate..=max_rate).contains(&44_100) {
            44_100
        } else if (min_rate..=max_rate).contains(&48_000) {
            48_000
        } else {
            min_rate
        };

        Ok(range.with_sample_rate(sample_rate))
    }

    fn build_stream(
        device: &cpal::Device,
        config: &cpal::SupportedStreamConfig,
        state: Arc<RecordingSharedState>,
    ) -> Result<cpal::Stream, AudioServiceError> {
        let stream_config = config.config();

        let stream = match config.sample_format() {
            cpal::SampleFormat::F32 => {
                let data_state = state.clone();
                let error_state = state.clone();

                device.build_input_stream::<f32, _, _>(
                    stream_config,
                    move |data, _| {
                        record_f32_samples(&data_state, data);
                    },
                    move |_error| {
                        let _guard = CallbackGuard::new(error_state.clone());

                        if error_state.recording_enabled.load(Ordering::SeqCst) {
                            error_state.has_error.store(true, Ordering::SeqCst);
                        }
                    },
                    None,
                )
            }

            cpal::SampleFormat::I16 => {
                let data_state = state.clone();
                let error_state = state.clone();

                device.build_input_stream::<i16, _, _>(
                    stream_config,
                    move |data, _| {
                        record_i16_samples(&data_state, data);
                    },
                    move |_error| {
                        let _guard = CallbackGuard::new(error_state.clone());

                        if error_state.recording_enabled.load(Ordering::SeqCst) {
                            error_state.has_error.store(true, Ordering::SeqCst);
                        }
                    },
                    None,
                )
            }

            _ => {
                return Err(AudioServiceError::Internal(
                    "Unsupported microphone sample format.".into(),
                ));
            }
        };

        stream.map_err(|error| {
            AudioServiceError::Internal(format!("Could not build microphone input stream: {error}"))
        })
    }
}

impl AudioCaptureBackend for CpalCaptureBackend {
    fn start(&mut self) -> Result<(), AudioServiceError> {
        let mut stream_slot = self
            .stream
            .lock()
            .map_err(|_| AudioServiceError::Internal("Audio stream lock was poisoned.".into()))?;

        let mut recording_slot = self.recording.lock().map_err(|_| {
            AudioServiceError::Internal("Audio recording lock was poisoned.".into())
        })?;

        // A previous recording that failed to shut down must be reset first.
        if stream_slot.is_some() || recording_slot.is_some() {
            return Err(AudioServiceError::ConflictingOperation(
                "Previous recording has not been fully released.".into(),
            ));
        }

        let host = cpal::default_host();

        let device = host.default_input_device().ok_or_else(|| {
            AudioServiceError::Internal("No microphone input device is available.".into())
        })?;

        let config = Self::select_input_config(&device)?;
        let channels = config.channels();
        let sample_rate = config.sample_rate();

        let max_samples = compute_max_samples(self.max_duration_secs, sample_rate, channels)?;

        let state = Arc::new(RecordingSharedState {
            samples: Mutex::new(Vec::with_capacity(max_samples)),
            recording_enabled: AtomicBool::new(true),
            in_flight: AtomicUsize::new(0),
            has_error: AtomicBool::new(false),
            channels,
            sample_rate,
            max_samples,
        });

        let stream = Self::build_stream(&device, &config, state.clone())?;

        // Keep the stream paused until all shared state is ready.
        *recording_slot = Some(state.clone());
        *stream_slot = Some(stream);

        if let Some(stream) = stream_slot.as_ref()
            && let Err(error) = stream.play()
        {
            state.recording_enabled.store(false, Ordering::SeqCst);
            *stream_slot = None;
            *recording_slot = None;

            return Err(AudioServiceError::Internal(format!(
                "Could not start microphone stream: {error}"
            )));
        }

        Ok(())
    }

    fn stop(&mut self) -> Result<AudioBuffer, AudioServiceError> {
        let mut stream_slot = self
            .stream
            .lock()
            .map_err(|_| AudioServiceError::Internal("Audio stream lock was poisoned.".into()))?;

        let mut recording_slot = self.recording.lock().map_err(|_| {
            AudioServiceError::Internal("Audio recording lock was poisoned.".into())
        })?;

        let state = recording_slot
            .as_ref()
            .cloned()
            .ok_or_else(|| AudioServiceError::Internal("No active recording exists.".into()))?;

        // Prevent any new callback from modifying the sample buffer.
        state.recording_enabled.store(false, Ordering::SeqCst);

        if let Some(stream) = stream_slot.as_ref() {
            stream.pause().map_err(|error| {
                AudioServiceError::Internal(format!("Could not pause microphone stream: {error}"))
            })?;
        }

        // Do not release the buffer or stream unless callbacks have drained.
        wait_for_callbacks(&state)?;

        let samples = {
            let mut buffer = state.samples.lock().map_err(|_| {
                AudioServiceError::Internal("Audio buffer lock was poisoned.".into())
            })?;

            std::mem::take(&mut *buffer)
        };

        let has_error = state.has_error.load(Ordering::SeqCst);
        let channels = state.channels;
        let sample_rate = state.sample_rate;

        // All successful shutdown work is complete. Release the stream and
        // recording state before returning the buffer.
        *stream_slot = None;
        *recording_slot = None;

        if has_error {
            return Err(AudioServiceError::Internal(
                "The microphone reported a recording error.".into(),
            ));
        }

        let channel_count = usize::from(channels);

        if channel_count == 0 || samples.len() % channel_count != 0 {
            return Err(AudioServiceError::Internal(
                "Recorded audio contains an invalid number of samples.".into(),
            ));
        }

        let frames = samples.len() / channel_count;

        Ok(AudioBuffer {
            frames,
            channels,
            sample_rate,
            samples,
        })
    }

    fn reset(&mut self) -> Result<(), AudioServiceError> {
        let mut stream_slot = self
            .stream
            .lock()
            .map_err(|_| AudioServiceError::Internal("Audio stream lock was poisoned.".into()))?;

        let mut recording_slot = self.recording.lock().map_err(|_| {
            AudioServiceError::Internal("Audio recording lock was poisoned.".into())
        })?;

        if let Some(state) = recording_slot.as_ref() {
            state.recording_enabled.store(false, Ordering::SeqCst);

            if let Some(stream) = stream_slot.as_ref() {
                stream.pause().map_err(|error| {
                    AudioServiceError::Internal(format!(
                        "Could not pause microphone stream during reset: {error}"
                    ))
                })?;
            }

            // Retain both resources if draining times out.
            wait_for_callbacks(state)?;
        }

        // Safe to release only after the callbacks have drained.
        *stream_slot = None;
        *recording_slot = None;

        Ok(())
    }
}

// -----------------------------------------------------------------------------
// Audio service
// -----------------------------------------------------------------------------

pub struct AudioService {
    policy: RecordingPolicy,
    state: RecordingState,
    backend: Option<Box<dyn AudioCaptureBackend + Send + Sync>>,
    operation_id: Option<String>,
}

impl AudioService {
    pub fn new(
        policy: RecordingPolicy,
        backend: Option<Box<dyn AudioCaptureBackend + Send + Sync>>,
    ) -> Self {
        Self {
            policy,
            state: RecordingState::Idle,
            backend,
            operation_id: None,
        }
    }

    pub fn max_duration_secs(&self) -> u64 {
        self.policy.max_duration_secs
    }

    pub fn start(&mut self, operation_id: String) -> Result<(), AudioServiceError> {
        if self.state == RecordingState::Recording {
            return Err(AudioServiceError::ConflictingOperation(operation_id));
        }

        self.backend
            .as_mut()
            .ok_or_else(|| AudioServiceError::Internal("No audio backend.".into()))?
            .start()?;

        self.state = RecordingState::Recording;
        self.operation_id = Some(operation_id);

        Ok(())
    }

    pub fn stop(&mut self) -> Result<AudioBuffer, AudioServiceError> {
        if self.state != RecordingState::Recording {
            return Err(AudioServiceError::Internal(
                "No active recording exists.".into(),
            ));
        }

        let buffer = self
            .backend
            .as_mut()
            .ok_or_else(|| AudioServiceError::Internal("No audio backend.".into()))?
            .stop()?;

        self.state = RecordingState::Stopped;
        self.operation_id = None;

        Ok(buffer)
    }

    pub fn reset(&mut self) -> Result<(), AudioServiceError> {
        if let Some(backend) = self.backend.as_mut() {
            backend.reset()?;
        }

        self.state = RecordingState::Idle;
        self.operation_id = None;

        Ok(())
    }

    #[allow(dead_code)]
    pub fn state(&self) -> &RecordingState {
        &self.state
    }

    pub fn operation_id(&self) -> Option<&str> {
        self.operation_id.as_deref()
    }
}

// -----------------------------------------------------------------------------
// Unit tests: no physical microphone required
// -----------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initial_idle_state() {
        let service = AudioService::new(
            RecordingPolicy {
                max_duration_secs: 60,
            },
            None,
        );

        assert_eq!(*service.state(), RecordingState::Idle);
        assert_eq!(service.operation_id(), None);
    }

    #[test]
    fn successful_start_stores_operation_id() {
        let mut service = AudioService::new(
            RecordingPolicy {
                max_duration_secs: 60,
            },
            Some(Box::new(FakeCaptureBackend::new())),
        );

        service.start("op1".into()).unwrap();

        assert_eq!(*service.state(), RecordingState::Recording);
        assert_eq!(service.operation_id(), Some("op1"));
    }

    #[test]
    fn second_start_is_rejected() {
        let mut service = AudioService::new(
            RecordingPolicy {
                max_duration_secs: 60,
            },
            Some(Box::new(FakeCaptureBackend::new())),
        );

        service.start("op1".into()).unwrap();

        assert!(matches!(
            service.start("op2".into()),
            Err(AudioServiceError::ConflictingOperation(_))
        ));

        assert_eq!(service.operation_id(), Some("op1"));
    }

    #[test]
    fn missing_backend_returns_error() {
        let mut service = AudioService::new(
            RecordingPolicy {
                max_duration_secs: 60,
            },
            None,
        );

        assert!(matches!(
            service.start("op1".into()),
            Err(AudioServiceError::Internal(_))
        ));
    }

    #[test]
    fn stop_returns_audio_buffer() {
        let mut service = AudioService::new(
            RecordingPolicy {
                max_duration_secs: 60,
            },
            Some(Box::new(FakeCaptureBackend::new())),
        );

        service.start("op1".into()).unwrap();
        let buffer = service.stop().unwrap();

        assert_eq!(buffer.frames, 10);
        assert_eq!(buffer.channels, 1);
        assert_eq!(buffer.sample_rate, 44_100);
        assert_eq!(buffer.samples.len(), 10);
        assert_eq!(*service.state(), RecordingState::Stopped);
        assert_eq!(service.operation_id(), None);
    }

    #[test]
    fn repeated_recording_cycles_work() {
        let mut service = AudioService::new(
            RecordingPolicy {
                max_duration_secs: 60,
            },
            Some(Box::new(FakeCaptureBackend::new())),
        );

        for index in 0..3 {
            service.start(format!("op{index}")).unwrap();
            let buffer = service.stop().unwrap();

            assert_eq!(buffer.frames, 10);
        }
    }

    #[test]
    fn reset_clears_operation_and_state() {
        let mut service = AudioService::new(
            RecordingPolicy {
                max_duration_secs: 60,
            },
            Some(Box::new(FakeCaptureBackend::new())),
        );

        service.start("op1".into()).unwrap();
        service.reset().unwrap();

        assert_eq!(*service.state(), RecordingState::Idle);
        assert_eq!(service.operation_id(), None);
    }

    #[test]
    fn backend_survives_reset() {
        let mut service = AudioService::new(
            RecordingPolicy {
                max_duration_secs: 60,
            },
            Some(Box::new(FakeCaptureBackend::new())),
        );

        service.start("op1".into()).unwrap();
        service.reset().unwrap();

        service.start("op2".into()).unwrap();
        let buffer = service.stop().unwrap();

        assert_eq!(buffer.frames, 10);
        assert_eq!(service.operation_id(), None);
    }

    #[test]
    fn capacity_uses_actual_audio_configuration() {
        let capacity = compute_max_samples(60, 48_000, 2).unwrap();

        assert_eq!(capacity, 5_760_000);
    }

    #[test]
    fn capacity_rejects_zero_channels() {
        assert!(compute_max_samples(60, 44_100, 0).is_err());
    }

    #[test]
    fn capacity_rejects_zero_sample_rate() {
        assert!(compute_max_samples(60, 0, 1).is_err());
    }

    #[test]
    fn capacity_rejects_zero_duration() {
        assert!(compute_max_samples(0, 44_100, 1).is_err());
    }

    #[test]
    fn f32_buffer_preserves_beginning_when_full() {
        let state = Arc::new(RecordingSharedState {
            samples: Mutex::new(vec![1.0, 2.0]),
            recording_enabled: AtomicBool::new(true),
            in_flight: AtomicUsize::new(0),
            has_error: AtomicBool::new(false),
            channels: 1,
            sample_rate: 44_100,
            max_samples: 4,
        });

        record_f32_samples(&state, &[3.0, 4.0, 5.0]);

        let samples = state.samples.lock().unwrap();

        assert_eq!(*samples, vec![1.0, 2.0, 3.0, 4.0]);
    }

    #[test]
    fn f32_buffer_keeps_complete_frames() {
        let state = Arc::new(RecordingSharedState {
            samples: Mutex::new(Vec::new()),
            recording_enabled: AtomicBool::new(true),
            in_flight: AtomicUsize::new(0),
            has_error: AtomicBool::new(false),
            channels: 2,
            sample_rate: 44_100,
            max_samples: 4,
        });

        record_f32_samples(&state, &[1.0, 2.0, 3.0]);

        let samples = state.samples.lock().unwrap();

        assert_eq!(*samples, vec![1.0, 2.0]);
    }

    #[test]
    fn i16_samples_are_normalized() {
        let state = Arc::new(RecordingSharedState {
            samples: Mutex::new(Vec::new()),
            recording_enabled: AtomicBool::new(true),
            in_flight: AtomicUsize::new(0),
            has_error: AtomicBool::new(false),
            channels: 1,
            sample_rate: 44_100,
            max_samples: 4,
        });

        record_i16_samples(&state, &[32_767, -32_768]);

        let samples = state.samples.lock().unwrap();

        assert_eq!(samples.len(), 2);
        assert!(samples[0] > 0.99);
        assert_eq!(samples[1], -1.0);
    }

    #[test]
    fn disabled_recording_does_not_append_samples() {
        let state = Arc::new(RecordingSharedState {
            samples: Mutex::new(Vec::new()),
            recording_enabled: AtomicBool::new(false),
            in_flight: AtomicUsize::new(0),
            has_error: AtomicBool::new(false),
            channels: 1,
            sample_rate: 44_100,
            max_samples: 4,
        });

        record_f32_samples(&state, &[1.0, 2.0]);

        assert!(state.samples.lock().unwrap().is_empty());
        assert_eq!(state.in_flight.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn callback_guard_decrements_counter() {
        let state = Arc::new(RecordingSharedState {
            samples: Mutex::new(Vec::new()),
            recording_enabled: AtomicBool::new(true),
            in_flight: AtomicUsize::new(0),
            has_error: AtomicBool::new(false),
            channels: 1,
            sample_rate: 44_100,
            max_samples: 4,
        });

        {
            let _guard = CallbackGuard::new(state.clone());
            assert_eq!(state.in_flight.load(Ordering::SeqCst), 1);
        }

        assert_eq!(state.in_flight.load(Ordering::SeqCst), 0);
    }
}
