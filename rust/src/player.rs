use crate::audio::AudioBackend;
use crate::eq::Equalizer;
use crate::model::{Library, SortColumn, SortDirection, Track};
use crate::queue::{Queue, RepeatMode};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaybackState {
    Stopped,
    Playing,
    Paused,
}

pub struct Player<B: AudioBackend> {
    pub library: Library,
    pub queue: Queue,
    pub eq: Equalizer,
    pub backend: B,
    pub state: PlaybackState,
    pub volume: f32,
}

impl<B: AudioBackend> Player<B> {
    pub fn new(backend: B) -> Self {
        Self {
            library: Library::new(),
            queue: Queue::default(),
            eq: Equalizer::new(44_100),
            backend,
            state: PlaybackState::Stopped,
            volume: 1.0,
        }
    }

    pub fn play_library_sorted(
        &mut self,
        column: SortColumn,
        dir: SortDirection,
        start_index: usize,
    ) -> Result<Option<Track>, String> {
        let ids: Vec<String> = self
            .library
            .sorted_tracks(column, dir)
            .into_iter()
            .map(|t| t.id.clone())
            .collect();
        self.queue.set_context(ids, start_index);
        self.play_current()
    }

    pub fn play_track_id(&mut self, track_id: &str) -> Result<Track, String> {
        let track = self
            .library
            .get_track(track_id)
            .cloned()
            .ok_or_else(|| format!("track not found: {track_id}"))?;
        self.backend.play_file(&track.path, &self.eq)?;
        self.state = PlaybackState::Playing;
        Ok(track)
    }

    pub fn play_current(&mut self) -> Result<Option<Track>, String> {
        let Some(id) = self.queue.current().map(|s| s.to_string()) else {
            self.stop();
            return Ok(None);
        };
        let track = self.play_track_id(&id)?;
        Ok(Some(track))
    }

    pub fn next_track(&mut self) -> Result<Option<Track>, String> {
        let Some(id) = self.queue.next() else {
            self.stop();
            return Ok(None);
        };
        let track = self.play_track_id(&id)?;
        Ok(Some(track))
    }

    pub fn prev_track(&mut self) -> Result<Option<Track>, String> {
        let Some(id) = self.queue.prev() else {
            return Ok(None);
        };
        let track = self.play_track_id(&id)?;
        Ok(Some(track))
    }

    pub fn toggle_pause(&mut self) {
        match self.state {
            PlaybackState::Playing => {
                self.backend.pause();
                self.state = PlaybackState::Paused;
            }
            PlaybackState::Paused => {
                self.backend.resume();
                self.state = PlaybackState::Playing;
            }
            PlaybackState::Stopped => {}
        }
    }

    pub fn stop(&mut self) {
        self.backend.stop();
        self.state = PlaybackState::Stopped;
    }

    pub fn set_volume(&mut self, volume: f32) {
        self.volume = volume.clamp(0.0, 2.0);
        self.backend.set_volume(self.volume);
    }

    pub fn set_repeat(&mut self, mode: RepeatMode) {
        self.queue.set_repeat(mode);
    }

    pub fn set_shuffle(&mut self, enabled: bool) {
        self.queue.set_shuffle(enabled);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::NullAudioBackend;
    use std::f32::consts::PI;
    use std::fs;
    use std::path::PathBuf;

    fn write_test_wav(path: &PathBuf, sample_rate: u32, duration_ms: u32, freq_hz: f32) {
        let num_frames = (sample_rate as u64 * duration_ms as u64 / 1000) as usize;
        let channels: u16 = 2;
        let bits_per_sample: u16 = 16;
        let byte_rate = sample_rate * channels as u32 * (bits_per_sample as u32 / 8);
        let block_align = channels * (bits_per_sample / 8);
        let data_size = (num_frames * block_align as usize) as u32;
        let mut buf = Vec::with_capacity(44 + data_size as usize);
        buf.extend_from_slice(b"RIFF");
        buf.extend_from_slice(&(36 + data_size).to_le_bytes());
        buf.extend_from_slice(b"WAVE");
        buf.extend_from_slice(b"fmt ");
        buf.extend_from_slice(&16u32.to_le_bytes());
        buf.extend_from_slice(&1u16.to_le_bytes()); // PCM
        buf.extend_from_slice(&channels.to_le_bytes());
        buf.extend_from_slice(&sample_rate.to_le_bytes());
        buf.extend_from_slice(&byte_rate.to_le_bytes());
        buf.extend_from_slice(&block_align.to_le_bytes());
        buf.extend_from_slice(&bits_per_sample.to_le_bytes());
        buf.extend_from_slice(b"data");
        buf.extend_from_slice(&data_size.to_le_bytes());
        for i in 0..num_frames {
            let t = i as f32 / sample_rate as f32;
            let s = (2.0 * PI * freq_hz * t).sin() * 0.5;
            let pcm = (s * i16::MAX as f32) as i16;
            buf.extend_from_slice(&pcm.to_le_bytes());
            buf.extend_from_slice(&pcm.to_le_bytes());
        }
        fs::write(path, buf).expect("write wav");
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "bloodify-rs-test-{}-{}",
            tag,
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("mkdir");
        dir
    }

    #[test]
    fn library_scan_search_sort_and_playlists_undo() {
        let dir = temp_dir("lib");
        write_test_wav(&dir.join("Daft Punk - Aerodynamic.wav"), 44_100, 250, 440.0);
        write_test_wav(&dir.join("Boards of Canada - Roygbiv.wav"), 44_100, 500, 330.0);
        write_test_wav(&dir.join("Aphex Twin - Xtal.wav"), 44_100, 150, 220.0);

        let mut lib = Library::new();
        let added = lib.scan_dir(&dir).expect("scan");
        assert_eq!(added, 3);
        assert_eq!(lib.tracks.len(), 3);

        // Search
        let hits = lib.search("daft");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].title, "Aerodynamic");

        // Sort by duration ascending
        let by_dur = lib.sorted_tracks(SortColumn::Duration, SortDirection::Asc);
        assert_eq!(by_dur[0].title, "Xtal");
        assert_eq!(by_dur[2].title, "Roygbiv");

        // Playlist CRUD + undo
        let first_id = by_dur[0].id.clone();
        let pl = lib.create_playlist("Night Drive", Some("Electronic".into()));
        assert!(lib.add_to_playlist(&pl, &first_id));
        assert_eq!(lib.playlist_tracks(&pl).len(), 1);
        assert!(lib.rename_playlist(&pl, "Late Night"));
        assert_eq!(lib.playlists[0].name, "Late Night");
        assert!(lib.undo());
        assert_eq!(lib.playlists[0].name, "Night Drive");

        // JSON persistence round-trip
        let json_path = dir.join("library.json");
        lib.save_json(&json_path).expect("save");
        let reloaded = Library::load_json(&json_path).expect("load");
        assert_eq!(reloaded.tracks.len(), 3);
        assert_eq!(reloaded.playlists.len(), 1);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn player_decodes_and_navigates_queue_with_shuffle_and_repeat() {
        let dir = temp_dir("player");
        write_test_wav(&dir.join("Artist A - One.wav"), 44_100, 200, 440.0);
        write_test_wav(&dir.join("Artist B - Two.wav"), 44_100, 200, 550.0);
        write_test_wav(&dir.join("Artist C - Three.wav"), 44_100, 200, 660.0);

        let mut player = Player::new(NullAudioBackend::default());
        player.library.scan_dir(&dir).expect("scan");
        let first = player
            .play_library_sorted(SortColumn::Title, SortDirection::Asc, 0)
            .expect("play")
            .expect("track");
        assert_eq!(first.title, "One");
        assert_eq!(player.state, PlaybackState::Playing);
        let decoded = player.backend.last_decoded.as_ref().expect("decoded");
        assert_eq!(decoded.channels, 2);
        assert_eq!(decoded.sample_rate, 44_100);
        assert!(decoded.duration_ms >= 195 && decoded.duration_ms <= 205);

        // Manual up-next takes priority over context
        let three_id = player.library.search("Three")[0].id.clone();
        player.queue.enqueue(three_id);
        let up_next = player.next_track().expect("next").expect("track");
        assert_eq!(up_next.title, "Three");

        // Pause / resume
        player.toggle_pause();
        assert_eq!(player.state, PlaybackState::Paused);
        player.toggle_pause();
        assert_eq!(player.state, PlaybackState::Playing);

        // Repeat One stays on same track
        player.set_repeat(RepeatMode::One);
        let cur = player.queue.current().unwrap().to_string();
        let again = player.next_track().expect("repeat").expect("track");
        assert_eq!(again.id, cur);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn equalizer_biquad_processes_stereo_signal() {
        let mut eq = Equalizer::new(44_100);
        assert!(eq.set_preset("bass-boost"));
        assert!(eq.enabled);
        let mut peak = 0.0_f32;
        for i in 0..4000 {
            let s = (2.0 * PI * 60.0 * i as f32 / 44_100.0).sin() * 0.25;
            let out_l = eq.process_sample(s, 0);
            let out_r = eq.process_sample(s, 1);
            assert!((out_l - out_r).abs() < 1e-6);
            peak = peak.max(out_l.abs());
        }
        // Bass boost (+5 dB at 62 Hz) should amplify a 60 Hz sine above 0.25
        assert!(peak > 0.35, "expected bass boost amplification, got {peak}");
    }
}

#[cfg(test)]
mod queue_tests {
    use crate::queue::{Queue, RepeatMode};

    #[test]
    fn shuffle_and_repeat_all_wrap_cleanly() {
        let mut q = Queue::new(42);
        let ids: Vec<String> = (1..=5).map(|i| format!("t{i}")).collect();
        q.set_context(ids.clone(), 0);
        assert_eq!(q.current(), Some("t1"));

        q.set_shuffle(true);
        // Current track stays at position 0 when shuffle is toggled on
        assert_eq!(q.current(), Some("t1"));

        let mut seen = vec![q.current().unwrap().to_string()];
        while let Some(next) = q.next() {
            seen.push(next);
        }
        assert_eq!(seen.len(), 5);
        for id in &ids {
            assert!(seen.contains(id), "missing {id} in shuffled pass");
        }

        // Repeat All wraps back to start
        q.set_repeat(RepeatMode::All);
        assert_eq!(q.next().as_deref(), Some("t1"));
    }
}
