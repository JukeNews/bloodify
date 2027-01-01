use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Track {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_ms: u64,
    pub track_number: u32,
    pub path: PathBuf,
    pub format: String,
    pub added_at: u64,
    pub liked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Playlist {
    pub id: String,
    pub name: String,
    pub folder: Option<String>,
    pub track_ids: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortColumn {
    Title,
    Artist,
    Album,
    Duration,
    AddedAt,
    TrackNumber,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortDirection {
    Asc,
    Desc,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
enum UndoOp {
    RestorePlaylists(Vec<Playlist>),
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct Library {
    pub tracks: Vec<Track>,
    pub playlists: Vec<Playlist>,
    #[serde(skip)]
    undo_stack: Vec<UndoOp>,
    #[serde(skip)]
    next_playlist_seq: u64,
}

const SUPPORTED_EXTS: &[&str] = &["wav", "ogg", "flac", "mp3"];

impl Library {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_track(&mut self, track: Track) {
        if let Some(existing) = self.tracks.iter_mut().find(|t| t.id == track.id) {
            *existing = track;
        } else {
            self.tracks.push(track);
        }
    }

    pub fn get_track(&self, id: &str) -> Option<&Track> {
        self.tracks.iter().find(|t| t.id == id)
    }

    pub fn toggle_like(&mut self, id: &str) -> Option<bool> {
        let track = self.tracks.iter_mut().find(|t| t.id == id)?;
        track.liked = !track.liked;
        Some(track.liked)
    }

    pub fn liked_tracks(&self) -> Vec<&Track> {
        self.tracks.iter().filter(|t| t.liked).collect()
    }

    /// Recursively scan a directory for local audio files (.wav, .ogg, .flac, .mp3).
    pub fn scan_dir(&mut self, root: &Path) -> std::io::Result<usize> {
        let mut found = Vec::new();
        collect_audio_files(root, &mut found)?;
        found.sort();

        let mut added = 0usize;
        for path in found {
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            let stem = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("Unknown")
                .to_string();
            let (artist, title) = parse_filename_metadata(&stem);
            let album = path
                .parent()
                .and_then(|p| p.file_name())
                .and_then(|n| n.to_str())
                .unwrap_or("Local Files")
                .to_string();
            let id = format!("local:{}", path.to_string_lossy());
            let duration_ms = probe_wav_duration_ms(&path).unwrap_or(0);
            let added_at = fs::metadata(&path)
                .ok()
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0);

            if self.get_track(&id).is_none() {
                added += 1;
            }
            self.add_track(Track {
                id,
                title,
                artist,
                album,
                duration_ms,
                track_number: 0,
                path,
                format: ext,
                added_at,
                liked: false,
            });
        }
        Ok(added)
    }

    /// Case-insensitive substring search across title, artist, and album.
    pub fn search(&self, query: &str) -> Vec<&Track> {
        let q = query.trim().to_ascii_lowercase();
        if q.is_empty() {
            return self.tracks.iter().collect();
        }
        self.tracks
            .iter()
            .filter(|t| {
                t.title.to_ascii_lowercase().contains(&q)
                    || t.artist.to_ascii_lowercase().contains(&q)
                    || t.album.to_ascii_lowercase().contains(&q)
            })
            .collect()
    }

    /// Return tracks sorted by a column and direction, matching Bloodify's sorted list model.
    pub fn sorted_tracks(&self, column: SortColumn, dir: SortDirection) -> Vec<&Track> {
        let mut out: Vec<&Track> = self.tracks.iter().collect();
        out.sort_by(|a, b| {
            let ord = match column {
                SortColumn::Title => a
                    .title
                    .to_ascii_lowercase()
                    .cmp(&b.title.to_ascii_lowercase()),
                SortColumn::Artist => a
                    .artist
                    .to_ascii_lowercase()
                    .cmp(&b.artist.to_ascii_lowercase())
                    .then_with(|| a.album.to_ascii_lowercase().cmp(&b.album.to_ascii_lowercase()))
                    .then_with(|| a.track_number.cmp(&b.track_number)),
                SortColumn::Album => a
                    .album
                    .to_ascii_lowercase()
                    .cmp(&b.album.to_ascii_lowercase())
                    .then_with(|| a.track_number.cmp(&b.track_number)),
                SortColumn::Duration => a.duration_ms.cmp(&b.duration_ms),
                SortColumn::AddedAt => a.added_at.cmp(&b.added_at),
                SortColumn::TrackNumber => a.track_number.cmp(&b.track_number),
            };
            match dir {
                SortDirection::Asc => ord,
                SortDirection::Desc => ord.reverse(),
            }
        });
        out
    }

    fn snapshot_for_undo(&mut self) {
        self.undo_stack
            .push(UndoOp::RestorePlaylists(self.playlists.clone()));
    }

    pub fn undo(&mut self) -> bool {
        match self.undo_stack.pop() {
            Some(UndoOp::RestorePlaylists(prev)) => {
                self.playlists = prev;
                true
            }
            None => false,
        }
    }

    pub fn create_playlist(&mut self, name: impl Into<String>, folder: Option<String>) -> String {
        self.snapshot_for_undo();
        self.next_playlist_seq += 1;
        let id = format!("pl-{}", self.next_playlist_seq);
        self.playlists.push(Playlist {
            id: id.clone(),
            name: name.into(),
            folder,
            track_ids: Vec::new(),
        });
        id
    }

    pub fn rename_playlist(&mut self, id: &str, new_name: impl Into<String>) -> bool {
        if self.playlists.iter().any(|p| p.id == id) {
            self.snapshot_for_undo();
            if let Some(p) = self.playlists.iter_mut().find(|p| p.id == id) {
                p.name = new_name.into();
                return true;
            }
        }
        false
    }

    pub fn delete_playlist(&mut self, id: &str) -> bool {
        if let Some(pos) = self.playlists.iter().position(|p| p.id == id) {
            self.snapshot_for_undo();
            self.playlists.remove(pos);
            true
        } else {
            false
        }
    }

    pub fn add_to_playlist(&mut self, playlist_id: &str, track_id: &str) -> bool {
        if self.get_track(track_id).is_none() {
            return false;
        }
        if self.playlists.iter().any(|p| p.id == playlist_id) {
            self.snapshot_for_undo();
            if let Some(p) = self.playlists.iter_mut().find(|p| p.id == playlist_id) {
                p.track_ids.push(track_id.to_string());
                return true;
            }
        }
        false
    }

    pub fn remove_from_playlist(&mut self, playlist_id: &str, index: usize) -> bool {
        if self
            .playlists
            .iter()
            .any(|p| p.id == playlist_id && index < p.track_ids.len())
        {
            self.snapshot_for_undo();
            if let Some(p) = self.playlists.iter_mut().find(|p| p.id == playlist_id) {
                p.track_ids.remove(index);
                return true;
            }
        }
        false
    }

    pub fn playlist_tracks(&self, playlist_id: &str) -> Vec<&Track> {
        let Some(pl) = self.playlists.iter().find(|p| p.id == playlist_id) else {
            return Vec::new();
        };
        let by_id: HashMap<&str, &Track> = self.tracks.iter().map(|t| (t.id.as_str(), t)).collect();
        pl.track_ids
            .iter()
            .filter_map(|id| by_id.get(id.as_str()).copied())
            .collect()
    }

    pub fn save_json(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let data = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
        fs::write(path, data)
    }

    pub fn load_json(path: &Path) -> std::io::Result<Self> {
        let data = fs::read_to_string(path)?;
        let mut lib: Library = serde_json::from_str(&data)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        lib.next_playlist_seq = lib.playlists.len() as u64;
        Ok(lib)
    }
}

fn collect_audio_files(dir: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    if !dir.exists() {
        return Ok(());
    }
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            collect_audio_files(&path, out)?;
        } else if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            if SUPPORTED_EXTS.contains(&ext.to_ascii_lowercase().as_str()) {
                out.push(path);
            }
        }
    }
    Ok(())
}

fn parse_filename_metadata(stem: &str) -> (String, String) {
    if let Some((artist, title)) = stem.split_once(" - ") {
        (artist.trim().to_string(), title.trim().to_string())
    } else {
        ("Unknown Artist".to_string(), stem.trim().to_string())
    }
}

/// Fast WAV header duration probe so local WAV libraries report accurate track lengths without full decode.
fn probe_wav_duration_ms(path: &Path) -> Option<u64> {
    if !path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("wav"))
        .unwrap_or(false)
    {
        return None;
    }
    let bytes = fs::read(path).ok()?;
    if bytes.len() < 44 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return None;
    }
    let mut offset = 12usize;
    let mut byte_rate = 0u32;
    let mut data_size = 0u32;
    while offset + 8 <= bytes.len() {
        let chunk_id = &bytes[offset..offset + 4];
        let chunk_size = u32::from_le_bytes(bytes[offset + 4..offset + 8].try_into().ok()?);
        let body_start = offset + 8;
        if chunk_id == b"fmt " && body_start + 12 <= bytes.len() {
            byte_rate = u32::from_le_bytes(bytes[body_start + 8..body_start + 12].try_into().ok()?);
        } else if chunk_id == b"data" {
            data_size = chunk_size;
        }
        offset = body_start.saturating_add(chunk_size as usize);
        if offset % 2 == 1 {
            offset += 1;
        }
    }
    if byte_rate == 0 {
        return None;
    }
    Some((data_size as u64 * 1000) / byte_rate as u64)
}
