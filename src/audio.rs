use std::f32::consts::PI;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample, StreamConfig};

use crate::config::Config;

#[derive(Debug, Clone)]
pub enum AudioEvent {
    PingSucceeded { device: String },
    PingFailed { error: String },
}

/// Generates a mono low-frequency sine pulse with a raised-cosine (Hann) fade-in and fade-out
/// so the first and last samples sit at 0.0 and avoid clicks or pops.
pub fn generate_pulse(sample_rate: u32, freq_hz: f32, amplitude: f32, duration_ms: u64) -> Vec<f32> {
    let total_frames = ((sample_rate as u64 * duration_ms) / 1000).max(1) as usize;
    let fade_frames = (total_frames / 4).max(1);
    let mut samples = Vec::with_capacity(total_frames);

    for i in 0..total_frames {
        let env = if total_frames <= 2 {
            0.0
        } else if i < fade_frames {
            let t = i as f32 / fade_frames as f32;
            0.5 * (1.0 - (PI * t).cos())
        } else if i >= total_frames - fade_frames {
            let rem = total_frames - 1 - i;
            let t = rem as f32 / fade_frames as f32;
            0.5 * (1.0 - (PI * t).cos())
        } else {
            1.0
        };

        let phase = 2.0 * PI * freq_hz * (i as f32) / (sample_rate as f32);
        samples.push(env * amplitude * phase.sin());
    }

    samples
}

fn play_stream<T>(
    device: &cpal::Device,
    config: StreamConfig,
    pulse: Arc<Vec<f32>>,
    duration_ms: u64,
) -> Result<(), String>
where
    T: SizedSample + FromSample<f32>,
{
    let channels = config.channels as usize;
    let done = Arc::new(AtomicBool::new(false));
    let done_cb = Arc::clone(&done);
    let err_flag = Arc::new(Mutex::new(None::<String>));
    let err_cb = Arc::clone(&err_flag);

    let mut frame_idx = 0usize;
    let total_frames = pulse.len();

    let stream = device
        .build_output_stream(
            config,
            move |output: &mut [T], _: &cpal::OutputCallbackInfo| {
                for frame in output.chunks_mut(channels.max(1)) {
                    if frame_idx < total_frames {
                        let sample = T::from_sample(pulse[frame_idx]);
                        for ch in frame.iter_mut() {
                            *ch = sample;
                        }
                        frame_idx += 1;
                    } else {
                        for ch in frame.iter_mut() {
                            *ch = T::EQUILIBRIUM;
                        }
                    }
                }
                if frame_idx >= total_frames {
                    done_cb.store(true, Ordering::Release);
                }
            },
            move |err| {
                if let Ok(mut guard) = err_cb.lock() {
                    if guard.is_none() {
                        *guard = Some(err.to_string());
                    }
                }
            },
            Some(Duration::from_secs(2)),
        )
        .map_err(|e| format!("Failed to build output stream: {e}"))?;

    stream
        .play()
        .map_err(|e| format!("Failed to start output stream: {e}"))?;

    let deadline = Instant::now() + Duration::from_millis(duration_ms.saturating_add(400));
    while !done.load(Ordering::Acquire) && Instant::now() < deadline {
        if let Ok(guard) = err_flag.lock() {
            if let Some(err) = guard.as_ref() {
                return Err(err.clone());
            }
        }
        thread::sleep(Duration::from_millis(20));
    }

    // Brief drain so the audio buffer reaches the OS/Bluetooth stack before dropping the stream.
    thread::sleep(Duration::from_millis(50));
    drop(stream);

    if let Ok(guard) = err_flag.lock() {
        if let Some(err) = guard.as_ref() {
            return Err(err.clone());
        }
    }

    Ok(())
}

pub const AUDIBLE_TEST_FREQ_HZ: f32 = 440.0;
pub const AUDIBLE_TEST_AMPLITUDE: f32 = 0.125;
pub const AUDIBLE_TEST_DURATION_MS: u64 = 250;

pub fn current_default_device_name() -> Result<String, String> {
    let host = cpal::default_host();
    let device = host
        .default_output_device()
        .ok_or_else(|| "No default output device".to_string())?;
    Ok(device.to_string())
}

/// Opens the current default OS output device, plays a single pulse, and closes the stream.
pub fn ping_with_params(freq_hz: f32, amplitude: f32, duration_ms: u64) -> Result<String, String> {
    let host = cpal::default_host();
    let device = host
        .default_output_device()
        .ok_or_else(|| "No default output device".to_string())?;

    let device_name = device.to_string();
    let supported = device
        .default_output_config()
        .map_err(|e| format!("No default output config: {e}"))?;

    let sample_rate = supported.sample_rate();
    let sample_format = supported.sample_format();
    let stream_config: StreamConfig = supported.into();

    let pulse = Arc::new(generate_pulse(
        sample_rate,
        freq_hz,
        amplitude,
        duration_ms,
    ));

    match sample_format {
        SampleFormat::F32 => play_stream::<f32>(&device, stream_config, pulse, duration_ms)?,
        SampleFormat::I16 => play_stream::<i16>(&device, stream_config, pulse, duration_ms)?,
        SampleFormat::U16 => play_stream::<u16>(&device, stream_config, pulse, duration_ms)?,
        SampleFormat::I32 => play_stream::<i32>(&device, stream_config, pulse, duration_ms)?,
        SampleFormat::F64 => play_stream::<f64>(&device, stream_config, pulse, duration_ms)?,
        other => return Err(format!("Unsupported sample format: {other}")),
    }

    Ok(device_name)
}

pub fn ping_default_device(config: &Config) -> Result<String, String> {
    ping_with_params(config.freq_hz, config.amplitude(), config.duration_ms)
}

pub fn ping_audible_test() -> Result<String, String> {
    ping_with_params(
        AUDIBLE_TEST_FREQ_HZ,
        AUDIBLE_TEST_AMPLITUDE,
        AUDIBLE_TEST_DURATION_MS,
    )
}

struct WorkerState {
    config: Config,
    ping_now: bool,
    test_tone: bool,
    config_changed: bool,
    shutdown: bool,
}

pub struct AudioWorker {
    shared: Arc<(Mutex<WorkerState>, Condvar)>,
    handle: Option<JoinHandle<()>>,
}

impl AudioWorker {
    pub fn start<F>(initial_config: Config, on_event: F) -> Self
    where
        F: Fn(AudioEvent) + Send + 'static,
    {
        let ping_on_boot = initial_config.enabled;
        let shared = Arc::new((
            Mutex::new(WorkerState {
                config: initial_config,
                ping_now: ping_on_boot,
                test_tone: false,
                config_changed: false,
                shutdown: false,
            }),
            Condvar::new(),
        ));

        let worker_shared = Arc::clone(&shared);
        let handle = thread::Builder::new()
            .name("audio-pinger".to_string())
            .spawn(move || {
                let (lock, cvar) = &*worker_shared;
                let mut guard = lock.lock().expect("audio worker mutex poisoned");

                loop {
                    if guard.shutdown {
                        break;
                    }

                    if guard.test_tone {
                        guard.test_tone = false;
                        guard.config_changed = false;
                        drop(guard);

                        let event = match ping_audible_test() {
                            Ok(device) => AudioEvent::PingSucceeded { device },
                            Err(error) => AudioEvent::PingFailed { error },
                        };
                        on_event(event);

                        guard = lock.lock().expect("audio worker mutex poisoned");
                        continue;
                    }

                    if guard.ping_now {
                        guard.ping_now = false;
                        guard.config_changed = false;
                        let cfg = guard.config.clone();
                        drop(guard);

                        let event = match ping_default_device(&cfg) {
                            Ok(device) => AudioEvent::PingSucceeded { device },
                            Err(error) => AudioEvent::PingFailed { error },
                        };
                        on_event(event);

                        guard = lock.lock().expect("audio worker mutex poisoned");
                        continue;
                    }

                    if !guard.config.enabled {
                        guard = cvar.wait(guard).expect("audio worker mutex poisoned");
                        guard.config_changed = false;
                        continue;
                    }

                    let wait_dur = Duration::from_secs(guard.config.interval_secs);
                    let (next_guard, wait_res) = cvar
                        .wait_timeout(guard, wait_dur)
                        .expect("audio worker mutex poisoned");
                    guard = next_guard;

                    if guard.shutdown {
                        break;
                    }

                    if guard.config_changed {
                        guard.config_changed = false;
                        continue;
                    }

                    if wait_res.timed_out() && guard.config.enabled {
                        guard.ping_now = true;
                    }
                }
            })
            .expect("failed to spawn audio worker thread");

        Self {
            shared,
            handle: Some(handle),
        }
    }

    pub fn update_config(&self, config: Config) {
        let (lock, cvar) = &*self.shared;
        if let Ok(mut guard) = lock.lock() {
            let was_enabled = guard.config.enabled;
            let now_enabled = config.enabled;
            guard.config = config;
            guard.config_changed = true;
            if !was_enabled && now_enabled {
                guard.ping_now = true;
            }
            cvar.notify_one();
        }
    }

    pub fn ping_now(&self) {
        let (lock, cvar) = &*self.shared;
        if let Ok(mut guard) = lock.lock() {
            guard.ping_now = true;
            cvar.notify_one();
        }
    }

    pub fn test_tone(&self) {
        let (lock, cvar) = &*self.shared;
        if let Ok(mut guard) = lock.lock() {
            guard.test_tone = true;
            cvar.notify_one();
        }
    }

    pub fn shutdown(&mut self) {
        let (lock, cvar) = &*self.shared;
        if let Ok(mut guard) = lock.lock() {
            guard.shutdown = true;
            cvar.notify_one();
        }
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for AudioWorker {
    fn drop(&mut self) {
        self.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pulse_has_expected_length_and_zero_endpoints() {
        let pulse = generate_pulse(48_000, 35.0, 0.001, 200);
        assert_eq!(pulse.len(), 9_600);
        assert!(pulse[0].abs() < 1e-7);
        assert!(pulse[pulse.len() - 1].abs() < 1e-5);
    }

    #[test]
    fn pulse_stays_within_configured_amplitude() {
        let amp = 0.001;
        let pulse = generate_pulse(48_000, 35.0, amp, 200);
        let peak = pulse.iter().fold(0.0_f32, |m, &s| m.max(s.abs()));
        assert!(peak <= amp + 1e-6);
        assert!(peak > amp * 0.5);
    }

    #[test]
    fn audible_test_pulse_has_expected_envelope_and_level() {
        let pulse = generate_pulse(
            48_000,
            AUDIBLE_TEST_FREQ_HZ,
            AUDIBLE_TEST_AMPLITUDE,
            AUDIBLE_TEST_DURATION_MS,
        );
        assert_eq!(pulse.len(), 12_000);
        assert!(pulse[0].abs() < 1e-7);
        assert!(pulse[pulse.len() - 1].abs() < 1e-5);
        let peak = pulse.iter().fold(0.0_f32, |m, &s| m.max(s.abs()));
        assert!(peak <= AUDIBLE_TEST_AMPLITUDE + 1e-6);
        assert!(peak > AUDIBLE_TEST_AMPLITUDE * 0.8);
    }
}
