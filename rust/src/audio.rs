use crate::eq::Equalizer;
use rodio::{Decoder, OutputStream, OutputStreamHandle, Sink, Source};
use std::fs::File;
use std::io::BufReader;
use std::path::Path;
use std::time::Duration;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedAudioInfo {
    pub channels: u16,
    pub sample_rate: u32,
    pub total_samples: usize,
    pub duration_ms: u64,
}

/// Decode a local audio file (WAV, Ogg Vorbis, FLAC, MP3) into normalized f32 samples and metadata.
pub fn decode_file_info(path: &Path) -> Result<DecodedAudioInfo, String> {
    let file = File::open(path).map_err(|e| format!("open {}: {e}", path.display()))?;
    let decoder = Decoder::new(BufReader::new(file))
        .map_err(|e| format!("decode {}: {e}", path.display()))?;
    let channels = decoder.channels();
    let sample_rate = decoder.sample_rate();
    let total_samples = decoder.convert_samples::<f32>().count();
    let frames = if channels > 0 {
        total_samples / channels as usize
    } else {
        0
    };
    let duration_ms = if sample_rate > 0 {
        (frames as u64 * 1000) / sample_rate as u64
    } else {
        0
    };
    Ok(DecodedAudioInfo {
        channels,
        sample_rate,
        total_samples,
        duration_ms,
    })
}

struct EqSource<I> {
    inner: I,
    eq: Equalizer,
    channels: u16,
    sample_idx: usize,
}

impl<I> Iterator for EqSource<I>
where
    I: Source<Item = f32>,
{
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        let s = self.inner.next()?;
        let ch = if self.channels > 0 {
            self.sample_idx % self.channels as usize
        } else {
            0
        };
        self.sample_idx = self.sample_idx.wrapping_add(1);
        Some(self.eq.process_sample(s, ch))
    }
}

impl<I> Source for EqSource<I>
where
    I: Source<Item = f32>,
{
    fn current_frame_len(&self) -> Option<usize> {
        self.inner.current_frame_len()
    }
    fn channels(&self) -> u16 {
        self.inner.channels()
    }
    fn sample_rate(&self) -> u32 {
        self.inner.sample_rate()
    }
    fn total_duration(&self) -> Option<Duration> {
        self.inner.total_duration()
    }
}

pub trait AudioBackend {
    fn play_file(&mut self, path: &Path, eq: &Equalizer) -> Result<(), String>;
    fn pause(&mut self);
    fn resume(&mut self);
    fn stop(&mut self);
    fn set_volume(&mut self, volume: f32);
    fn is_paused(&self) -> bool;
}

/// Live cross-platform audio output via rodio (WASAPI on Windows, CoreAudio on macOS).
pub struct LiveAudioBackend {
    _stream: OutputStream,
    handle: OutputStreamHandle,
    sink: Option<Sink>,
    volume: f32,
}

impl LiveAudioBackend {
    pub fn try_new() -> Result<Self, String> {
        let (stream, handle) =
            OutputStream::try_default().map_err(|e| format!("audio device init failed: {e}"))?;
        Ok(Self {
            _stream: stream,
            handle,
            sink: None,
            volume: 1.0,
        })
    }
}

impl AudioBackend for LiveAudioBackend {
    fn play_file(&mut self, path: &Path, eq: &Equalizer) -> Result<(), String> {
        let file = File::open(path).map_err(|e| format!("open {}: {e}", path.display()))?;
        let decoder = Decoder::new(BufReader::new(file))
            .map_err(|e| format!("decode {}: {e}", path.display()))?;
        let channels = decoder.channels();
        let sr = decoder.sample_rate();
        let mut active_eq = Equalizer::new(sr);
        for (i, &g) in eq.gains_db().iter().enumerate() {
            active_eq.set_band_db(i, g);
        }
        let source = EqSource {
            inner: decoder.convert_samples::<f32>(),
            eq: active_eq,
            channels,
            sample_idx: 0,
        };
        let sink = Sink::try_new(&self.handle).map_err(|e| format!("audio sink: {e}"))?;
        sink.set_volume(self.volume);
        sink.append(source);
        if let Some(prev) = self.sink.take() {
            prev.stop();
        }
        self.sink = Some(sink);
        Ok(())
    }

    fn pause(&mut self) {
        if let Some(s) = &self.sink {
            s.pause();
        }
    }

    fn resume(&mut self) {
        if let Some(s) = &self.sink {
            s.play();
        }
    }

    fn stop(&mut self) {
        if let Some(s) = self.sink.take() {
            s.stop();
        }
    }

    fn set_volume(&mut self, volume: f32) {
        self.volume = volume.clamp(0.0, 2.0);
        if let Some(s) = &self.sink {
            s.set_volume(self.volume);
        }
    }

    fn is_paused(&self) -> bool {
        self.sink.as_ref().map(|s| s.is_paused()).unwrap_or(true)
    }
}

/// Headless audio backend for testing and environments without a sound card.
#[derive(Debug, Default)]
pub struct NullAudioBackend {
    pub last_played: Option<String>,
    pub last_decoded: Option<DecodedAudioInfo>,
    pub paused: bool,
    pub volume: f32,
}

impl AudioBackend for NullAudioBackend {
    fn play_file(&mut self, path: &Path, _eq: &Equalizer) -> Result<(), String> {
        let info = decode_file_info(path)?;
        self.last_played = Some(path.to_string_lossy().to_string());
        self.last_decoded = Some(info);
        self.paused = false;
        Ok(())
    }

    fn pause(&mut self) {
        self.paused = true;
    }

    fn resume(&mut self) {
        self.paused = false;
    }

    fn stop(&mut self) {
        self.last_played = None;
        self.paused = true;
    }

    fn set_volume(&mut self, volume: f32) {
        self.volume = volume.clamp(0.0, 2.0);
    }

    fn is_paused(&self) -> bool {
        self.paused
    }
}
