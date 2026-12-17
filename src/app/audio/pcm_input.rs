//! Runtime PCM input source used by Arkane's `BSP_PCM_2D` Wwise plug-in.
//!
//! This source is an input endpoint, rather than a bank-backed sound. Wwise
//! keeps the voice open while the host supplies frames. Until a producer has
//! supplied frames, the endpoint returns zero samples and remains alive.
use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
};
use hashbrown::HashMap;

const DEFAULT_CHANNELS: usize = 1;
const MAX_BUFFER_FRAMES: usize = 48_000 * 4;

static SOURCES: std::sync::LazyLock<Mutex<HashMap<u32, Arc<Source>>>> =
    std::sync::LazyLock::new(Default::default);

#[derive(Default)]
struct Buffer {
    start_frame: u64,
    next_frame: u64,
    samples: VecDeque<f32>,
}

/// The host-side endpoint for one Wwise PCM input source.
#[derive(Clone)]
pub(super) struct Source {
    channels: usize,
    buffer: Arc<Mutex<Buffer>>,
}

impl Source {
    /// Decode the five-byte `BSP_PCM_2D` source configuration. The first four
    /// bytes select the host input stream and the final byte selects the
    /// authored 2D endpoint. The installed game uses stream zero and one
    /// channel for this source.
    pub(super) fn bsp_pcm_2d(parameters: &[u8]) -> Result<Arc<Self>, String> {
        if parameters.len() != 5 {
            return Err(format!(
                "BSP_PCM_2D source requires five parameter bytes, got {}",
                parameters.len()
            ));
        }
        let stream = u32::from_le_bytes(parameters[..4].try_into().unwrap());
        if parameters[4] != 1 {
            return Err("unsupported BSP_PCM_2D source configuration".into());
        }
        Ok(source(stream))
    }

    /// Queue interleaved host frames for a future input voice. The current
    /// game path does not author a producer, so an empty queue is valid and
    /// produces live zero-fill instead of source exhaustion.
    #[allow(dead_code)]
    pub(super) fn push_interleaved(&self, samples: &[f32]) -> Result<(), String> {
        if samples.len() % self.channels != 0 {
            return Err("PCM input frame is not aligned to its channel count".into());
        }
        let mut buffer = self
            .buffer
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        buffer.samples.extend(samples.iter().copied());
        buffer.next_frame = buffer
            .next_frame
            .saturating_add((samples.len() / self.channels) as u64);
        let max_samples = MAX_BUFFER_FRAMES * self.channels;
        while buffer.samples.len() > max_samples {
            buffer.samples.pop_front();
            buffer.start_frame = buffer.start_frame.saturating_add(1);
        }
        Ok(())
    }

    pub(super) fn voice(&self) -> Voice {
        Voice {
            source: self.clone(),
        }
    }

    fn clear(&self) {
        let mut buffer = self
            .buffer
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        *buffer = Buffer::default();
    }
}

fn source(stream: u32) -> Arc<Source> {
    let mut sources = SOURCES.lock().unwrap_or_else(|error| error.into_inner());
    sources
        .entry(stream)
        .or_insert_with(|| {
            Arc::new(Source {
                channels: DEFAULT_CHANNELS,
                buffer: Arc::new(Mutex::new(Buffer::default())),
            })
        })
        .clone()
}

pub(super) fn push(stream: u32, samples: &[f32]) -> Result<(), String> {
    source(stream).push_interleaved(samples)
}

pub(super) fn reset() {
    for source in SOURCES
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .values()
    {
        source.clear();
    }
}

pub(super) struct Voice {
    source: Source,
}

impl Voice {
    pub(super) fn sample(&self, frame: usize, channel: usize) -> Option<f32> {
        if channel >= self.source.channels {
            return None;
        }
        let frame = frame as u64;
        let buffer = self
            .source
            .buffer
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        let Some(relative) = frame.checked_sub(buffer.start_frame) else {
            return Some(0.0);
        };
        if frame >= buffer.next_frame {
            return Some(0.0);
        }
        let Some(offset) = usize::try_from(relative)
            .ok()
            .and_then(|frame| frame.checked_mul(self.source.channels))
            .and_then(|offset| offset.checked_add(channel))
        else {
            return Some(0.0);
        };
        Some(buffer.samples.get(offset).copied().unwrap_or(0.0))
    }
}

#[cfg(test)]
mod tests {
    use super::Source;

    #[test]
    fn bsp_pcm_input_stays_alive_when_empty() {
        let source = Source::bsp_pcm_2d(&[101, 0, 0, 0, 1]).unwrap();
        let voice = source.voice();
        assert_eq!(voice.sample(0, 0), Some(0.0));
        assert_eq!(voice.sample(48_000, 0), Some(0.0));
    }

    #[test]
    fn queued_frames_are_read_without_turning_empty_input_into_eof() {
        let source = Source::bsp_pcm_2d(&[102, 0, 0, 0, 1]).unwrap();
        source.push_interleaved(&[0.25, -0.5]).unwrap();
        let voice = source.voice();
        assert_eq!(voice.sample(0, 0), Some(0.25));
        assert_eq!(voice.sample(1, 0), Some(-0.5));
        assert_eq!(voice.sample(2, 0), Some(0.0));
    }

    #[test]
    fn later_host_blocks_follow_the_source_clock() {
        let source = Source::bsp_pcm_2d(&[103, 0, 0, 0, 1]).unwrap();
        let voice = source.voice();
        assert_eq!(voice.sample(0, 0), Some(0.0));
        source.push_interleaved(&[0.75]).unwrap();
        assert_eq!(voice.sample(0, 0), Some(0.75));
        assert_eq!(voice.sample(1, 0), Some(0.0));
        source.push_interleaved(&[-0.25]).unwrap();
        assert_eq!(voice.sample(1, 0), Some(-0.25));
    }

    #[test]
    fn producer_routes_frames_to_the_authored_stream() {
        let source = Source::bsp_pcm_2d(&[104, 0, 0, 0, 1]).unwrap();
        super::push(104, &[0.5]).unwrap();
        assert_eq!(source.voice().sample(0, 0), Some(0.5));
    }
}
