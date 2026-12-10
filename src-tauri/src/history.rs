use crate::innertube::{PlaylistItem, TrackItem};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

pub const MAX_HISTORY_FILE_BYTES: u64 = 10 * 1024 * 1024;
pub const MAX_HISTORY_COMPACT_ENTRIES: usize = 20_000;
pub const MAX_TOP_TRACKS: usize = 50;
pub const MAX_TOP_ARTISTS: usize = 20;
pub const MAX_RECENT_TRACKS: usize = 30;
pub const MAX_LOCAL_PLAYLIST_TITLE_LEN: usize = 120;
pub const MAX_LOCAL_PLAYLIST_TRACKS: usize = 500;

const SECS_PER_DAY: u64 = 86_400;

static HISTORY_WRITE_LOCK: OnceLock<Mutex<()>> = OnceLock::new();
static PLAYLISTS_WRITE_LOCK: OnceLock<Mutex<()>> = OnceLock::new();
static TMP_FILE_SEQ: AtomicU64 = AtomicU64::new(0);
static LOCAL_PLAYLIST_SEQ: AtomicU64 = AtomicU64::new(0);

fn current_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn ensure_private_dir(dir: &Path) -> Result<(), String> {
    fs::create_dir_all(dir)
        .map_err(|e| format!("Falha ao criar diretório '{}': {e}", dir.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(dir, fs::Permissions::from_mode(0o700));
    }
    Ok(())
}

fn atomic_write_private_file(path: &Path, contents: &[u8], tmp_prefix: &str) -> Result<(), String> {
    let parent = path
        .parent()
        .ok_or_else(|| format!("Caminho inválido sem diretório pai: '{}'", path.display()))?;
    ensure_private_dir(parent)?;

    let seq = TMP_FILE_SEQ.fetch_add(1, Ordering::Relaxed) as u128;
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0)
        .wrapping_add(seq);
    let tmp_path = parent.join(format!(
        "{tmp_prefix}.{}.{}.tmp",
        std::process::id(),
        nanos
    ));

    let write_res: Result<(), String> = (|| {
        #[cfg(unix)]
        {
            use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
            let mut file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&tmp_path)
                .map_err(|e| format!("Falha ao criar arquivo temporário: {e}"))?;
            file.set_permissions(fs::Permissions::from_mode(0o600))
                .map_err(|e| format!("Falha ao aplicar permissão 0600: {e}"))?;
            file.write_all(contents)
                .map_err(|e| format!("Falha ao gravar arquivo temporário: {e}"))?;
            file.sync_all()
                .map_err(|e| format!("Falha ao sincronizar arquivo temporário: {e}"))?;
            Ok(())
        }

        #[cfg(not(unix))]
        {
            let mut file = OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(true)
                .open(&tmp_path)
                .map_err(|e| format!("Falha ao criar arquivo temporário: {e}"))?;
            file.write_all(contents)
                .map_err(|e| format!("Falha ao gravar arquivo temporário: {e}"))?;
            file.sync_all()
                .map_err(|e| format!("Falha ao sincronizar arquivo temporário: {e}"))?;
            Ok(())
        }
    })();

    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }

    #[cfg(windows)]
    {
        if let Err(first_err) = fs::rename(&tmp_path, path) {
            let _ = fs::remove_file(path);
            if let Err(second_err) = fs::rename(&tmp_path, path) {
                let _ = fs::remove_file(&tmp_path);
                return Err(format!(
                    "Falha ao substituir arquivo '{}': {first_err} / {second_err}",
                    path.display()
                ));
            }
        }
    }

    #[cfg(not(windows))]
    {
        if let Err(err) = fs::rename(&tmp_path, path) {
            let _ = fs::remove_file(&tmp_path);
            return Err(format!(
                "Falha ao substituir arquivo '{}': {err}",
                path.display()
            ));
        }
    }

    Ok(())
}

// ============================================================================
// 1. Listening History Storage (<app_data_dir>/listening_history.jsonl)
// ============================================================================

/// A single scrobbled track play stored as one compact JSONL line on disk.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PlayHistoryEntry {
    pub played_at_unix: u64,
    pub video_id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub thumbnail_url: String,
    pub duration_secs: f64,
    pub listened_secs: f64,
}

/// Resolves `<app_data_dir>/listening_history.jsonl`.
pub fn get_history_file_path() -> PathBuf {
    crate::persistence::get_app_data_dir().join("listening_history.jsonl")
}

fn compact_history_file_unlocked(path: &Path, keep_recent: usize) -> Result<(), String> {
    let entries = load_play_history_from_path(path);
    let start_idx = entries.len().saturating_sub(keep_recent);
    let kept = &entries[start_idx..];

    let mut buffer = Vec::with_capacity(kept.len().saturating_mul(160));
    for entry in kept {
        if let Ok(line) = serde_json::to_string(entry) {
            buffer.extend_from_slice(line.as_bytes());
            buffer.push(b'\n');
        }
    }

    atomic_write_private_file(path, &buffer, "listening_history")
}

fn append_play_event_to_path_unlocked(
    path: &Path,
    entry: &PlayHistoryEntry,
    max_file_bytes: u64,
    keep_recent_entries: usize,
) -> Result<(), String> {
    let parent = path
        .parent()
        .ok_or_else(|| format!("Caminho inválido sem diretório pai: '{}'", path.display()))?;
    ensure_private_dir(parent)?;

    let mut line = serde_json::to_string(entry)
        .map_err(|e| format!("Falha ao serializar evento de histórico: {e}"))?;
    line.push('\n');

    let needs_compact = {
        #[cfg(unix)]
        let mut file = {
            use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
            let file = OpenOptions::new()
                .create(true)
                .append(true)
                .mode(0o600)
                .open(path)
                .map_err(|e| format!("Falha ao abrir histórico '{}': {e}", path.display()))?;
            let _ = file.set_permissions(fs::Permissions::from_mode(0o600));
            file
        };

        #[cfg(not(unix))]
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .map_err(|e| format!("Falha ao abrir histórico '{}': {e}", path.display()))?;

        file.write_all(line.as_bytes())
            .map_err(|e| format!("Falha ao gravar evento de histórico: {e}"))?;
        file.flush()
            .map_err(|e| format!("Falha ao sincronizar histórico: {e}"))?;

        file.metadata().map(|m| m.len()).unwrap_or(0) > max_file_bytes
    };

    if needs_compact {
        compact_history_file_unlocked(path, keep_recent_entries)?;
    }

    Ok(())
}

fn append_play_event_to_path_with_limits(
    path: &Path,
    entry: &PlayHistoryEntry,
    max_file_bytes: u64,
    keep_recent_entries: usize,
) -> Result<(), String> {
    let _write_guard = HISTORY_WRITE_LOCK
        .get_or_init(|| Mutex::new(()))
        .lock()
        .unwrap_or_else(|e| e.into_inner());

    append_play_event_to_path_unlocked(path, entry, max_file_bytes, keep_recent_entries)
}

/// Appends a single `PlayHistoryEntry` line to a specific JSONL file path with locking,
/// `0600` permissions on Unix, and automatic atomic compaction if the file exceeds 10 MB.
pub fn append_play_event_to_path(path: &Path, entry: &PlayHistoryEntry) -> Result<(), String> {
    append_play_event_to_path_with_limits(
        path,
        entry,
        MAX_HISTORY_FILE_BYTES,
        MAX_HISTORY_COMPACT_ENTRIES,
    )
}

/// Appends a single `PlayHistoryEntry` line to `<app_data_dir>/listening_history.jsonl`.
pub fn append_play_event(entry: &PlayHistoryEntry) -> Result<(), String> {
    append_play_event_to_path(&get_history_file_path(), entry)
}

/// Race-safe, commutative, idempotent upsert of a `PlayHistoryEntry` at `path`.
///
/// Acquires `HISTORY_WRITE_LOCK` and evaluates `should_write()` while holding the lock.
/// If `should_write()` returns `false`, returns `Ok(false)` immediately without touching disk
/// (guaranteeing a cleared history file is never resurrected by a stale background flush).
///
/// If an existing entry with the same `(played_at_unix, video_id.trim())` is found (scanning
/// from the end), merges `listened_secs` monotonically via `max(...)`, backfills missing duration
/// or metadata fields, and atomically rewrites the file with `0600` permissions on Unix.
/// Otherwise appends a new JSONL line using the same private-file and compaction rules as
/// `append_play_event_to_path`.
pub fn upsert_play_event_to_path_if<F>(
    path: &Path,
    entry: &PlayHistoryEntry,
    should_write: F,
) -> Result<bool, String>
where
    F: FnOnce() -> bool,
{
    let _write_guard = HISTORY_WRITE_LOCK
        .get_or_init(|| Mutex::new(()))
        .lock()
        .unwrap_or_else(|e| e.into_inner());

    if !should_write() {
        return Ok(false);
    }

    let mut entries = load_play_history_from_path(path);
    let target_vid = entry.video_id.trim();
    if let Some(idx) = entries
        .iter()
        .rposition(|e| e.played_at_unix == entry.played_at_unix && e.video_id.trim() == target_vid)
    {
        let existing = &mut entries[idx];
        existing.listened_secs =
            sanitize_secs(existing.listened_secs).max(sanitize_secs(entry.listened_secs));
        if sanitize_secs(existing.duration_secs) <= 0.0 && sanitize_secs(entry.duration_secs) > 0.0
        {
            existing.duration_secs = sanitize_secs(entry.duration_secs);
        }
        if existing.title.trim().is_empty() && !entry.title.trim().is_empty() {
            existing.title = entry.title.clone();
        }
        if existing.artist.trim().is_empty() && !entry.artist.trim().is_empty() {
            existing.artist = entry.artist.clone();
        }
        if existing.thumbnail_url.trim().is_empty() && !entry.thumbnail_url.trim().is_empty() {
            existing.thumbnail_url = entry.thumbnail_url.clone();
        }

        let mut buffer = Vec::with_capacity(entries.len().saturating_mul(160));
        for item in &entries {
            let line = serde_json::to_string(item)
                .map_err(|e| format!("Falha ao serializar evento de histórico: {e}"))?;
            buffer.extend_from_slice(line.as_bytes());
            buffer.push(b'\n');
        }
        atomic_write_private_file(path, &buffer, "listening_history")?;
        return Ok(true);
    }

    append_play_event_to_path_unlocked(
        path,
        entry,
        MAX_HISTORY_FILE_BYTES,
        MAX_HISTORY_COMPACT_ENTRIES,
    )?;
    Ok(true)
}

/// Upserts a `PlayHistoryEntry` into a specific JSONL history file path unconditionally.
pub fn upsert_play_event_to_path(
    path: &Path,
    entry: &PlayHistoryEntry,
) -> Result<bool, String> {
    upsert_play_event_to_path_if(path, entry, || true)
}

/// Upserts a `PlayHistoryEntry` into `<app_data_dir>/listening_history.jsonl` only if
/// `should_write()` returns `true` while holding `HISTORY_WRITE_LOCK`.
pub fn upsert_play_event_if<F>(
    entry: &PlayHistoryEntry,
    should_write: F,
) -> Result<bool, String>
where
    F: FnOnce() -> bool,
{
    upsert_play_event_to_path_if(&get_history_file_path(), entry, should_write)
}

/// Reads all valid `PlayHistoryEntry` lines from a JSONL file path, safely skipping blank
/// or malformed lines without failing the entire load.
pub fn load_play_history_from_path(path: &Path) -> Vec<PlayHistoryEntry> {
    let Ok(file) = File::open(path) else {
        return Vec::new();
    };
    let reader = BufReader::new(file);
    let mut entries = Vec::new();
    for line_res in reader.lines() {
        let Ok(line) = line_res else {
            continue;
        };
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Ok(entry) = serde_json::from_str::<PlayHistoryEntry>(trimmed) {
            entries.push(entry);
        }
    }
    entries
}

/// Reads all valid `PlayHistoryEntry` lines from `<app_data_dir>/listening_history.jsonl`.
pub fn load_play_history() -> Vec<PlayHistoryEntry> {
    load_play_history_from_path(&get_history_file_path())
}

/// Removes the JSONL history file at `path` if it exists (synchronized under the write lock).
pub fn clear_play_history_at_path(path: &Path) -> Result<(), String> {
    let _write_guard = HISTORY_WRITE_LOCK
        .get_or_init(|| Mutex::new(()))
        .lock()
        .unwrap_or_else(|e| e.into_inner());

    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == ErrorKind::NotFound => Ok(()),
        Err(err) => Err(format!(
            "Falha ao remover histórico '{}': {err}",
            path.display()
        )),
    }
}

/// Removes `<app_data_dir>/listening_history.jsonl` if it exists.
pub fn clear_play_history() -> Result<(), String> {
    clear_play_history_at_path(&get_history_file_path())
}

// ============================================================================
// 2. Stats Aggregation & Scrobbler Helper
// ============================================================================

/// Aggregation window for listening statistics.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum StatsPeriod {
    Today,
    Week,
    Month,
    All,
}

impl StatsPeriod {
    pub fn from_str_lossy(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "today" => Self::Today,
            "week" | "weekly" => Self::Week,
            "month" | "monthly" => Self::Month,
            _ => Self::All,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Today => "today",
            Self::Week => "week",
            Self::Month => "month",
            Self::All => "all",
        }
    }

    fn cutoff_unix(self, now_unix: u64) -> u64 {
        match self {
            Self::Today => now_unix.saturating_sub(SECS_PER_DAY),
            Self::Week => now_unix.saturating_sub(7 * SECS_PER_DAY),
            Self::Month => now_unix.saturating_sub(30 * SECS_PER_DAY),
            Self::All => 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TopTrackStat {
    pub track: TrackItem,
    pub play_count: u64,
    pub total_listened_secs: f64,
    pub last_played_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TopArtistStat {
    pub artist: String,
    pub play_count: u64,
    pub total_listened_secs: f64,
    pub sample_thumbnail_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecentTrackItem {
    pub track: TrackItem,
    pub played_at_unix: u64,
    pub listened_secs: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ListeningStats {
    pub period: String,
    pub total_plays: u64,
    pub total_listened_secs: f64,
    pub unique_tracks: usize,
    pub unique_artists: usize,
    pub top_tracks: Vec<TopTrackStat>,
    pub top_artists: Vec<TopArtistStat>,
    pub recent_tracks: Vec<RecentTrackItem>,
}

fn sanitize_secs(val: f64) -> f64 {
    if val.is_finite() && val > 0.0 {
        val
    } else {
        0.0
    }
}

fn format_duration_text(duration_secs: f64) -> String {
    let total = sanitize_secs(duration_secs).round() as u64;
    let hours = total / 3600;
    let mins = (total % 3600) / 60;
    let secs = total % 60;
    if hours > 0 {
        format!("{hours}:{mins:02}:{secs:02}")
    } else {
        format!("{mins}:{secs:02}")
    }
}

fn history_entry_to_track_item(entry: &PlayHistoryEntry) -> TrackItem {
    let vid = entry.video_id.trim();
    let thumbnail_url = if !entry.thumbnail_url.trim().is_empty() {
        entry.thumbnail_url.clone()
    } else if !vid.is_empty() {
        format!("https://i.ytimg.com/vi/{vid}/hqdefault.jpg")
    } else {
        String::new()
    };
    let duration_secs = sanitize_secs(entry.duration_secs);
    TrackItem {
        video_id: vid.to_string(),
        title: entry.title.clone(),
        artist: entry.artist.clone(),
        album: entry.album.clone(),
        duration_text: format_duration_text(duration_secs),
        duration_secs,
        thumbnail_url,
    }
}

fn is_generic_artist_placeholder(normalized_lower: &str) -> bool {
    normalized_lower.is_empty()
        || normalized_lower == "youtube music"
        || normalized_lower == "unknown artist"
        || normalized_lower == "artista desconhecido"
}

/// Pure scrobbler rule: determines whether accumulated playback time qualifies as a counted play.
///
/// Always returns `false` when `accumulated_secs < 5.0` (or non-finite).
/// Otherwise uses `threshold = min(30.0, duration_secs * 0.5)` for tracks longer than 10s,
/// and `5.0` seconds for ultra-short tracks (<= 10s or unknown duration).
pub fn should_count_play(accumulated_secs: f64, duration_secs: f64) -> bool {
    if !accumulated_secs.is_finite() || accumulated_secs < 5.0 {
        return false;
    }
    let threshold = if duration_secs.is_finite() && duration_secs > 10.0 {
        30.0_f64.min(duration_secs * 0.5)
    } else {
        5.0
    };
    accumulated_secs >= threshold
}

struct ArtistAccumulator {
    artist: String,
    play_count: u64,
    total_listened_secs: f64,
    sample_thumbnail_url: String,
    last_played_at: u64,
    last_seq: usize,
}

struct RecentAccumulator {
    item: RecentTrackItem,
    last_seq: usize,
}

/// Aggregates listening statistics over `entries` filtered to the requested `period`
/// relative to `now_unix`.
pub fn compute_listening_stats(
    entries: &[PlayHistoryEntry],
    period: StatsPeriod,
    now_unix: u64,
) -> ListeningStats {
    let cutoff = period.cutoff_unix(now_unix);

    let mut total_plays: u64 = 0;
    let mut total_listened_secs: f64 = 0.0;
    let mut track_map: HashMap<String, TopTrackStat> = HashMap::new();
    let mut artist_map: HashMap<String, ArtistAccumulator> = HashMap::new();
    let mut recent_map: HashMap<String, RecentAccumulator> = HashMap::new();

    for (seq, entry) in entries.iter().enumerate() {
        if entry.played_at_unix < cutoff {
            continue;
        }

        let listened = sanitize_secs(entry.listened_secs);
        total_plays += 1;
        total_listened_secs += listened;

        let vid = entry.video_id.trim();
        if !vid.is_empty() {
            let track_item = history_entry_to_track_item(entry);

            match track_map.get_mut(vid) {
                Some(existing) => {
                    existing.play_count += 1;
                    existing.total_listened_secs += listened;
                    if entry.played_at_unix >= existing.last_played_at {
                        existing.last_played_at = entry.played_at_unix;
                        existing.track = track_item.clone();
                    }
                }
                None => {
                    track_map.insert(
                        vid.to_string(),
                        TopTrackStat {
                            track: track_item.clone(),
                            play_count: 1,
                            total_listened_secs: listened,
                            last_played_at: entry.played_at_unix,
                        },
                    );
                }
            }

            match recent_map.get_mut(vid) {
                Some(existing) => {
                    if entry.played_at_unix > existing.item.played_at_unix
                        || (entry.played_at_unix == existing.item.played_at_unix
                            && seq > existing.last_seq)
                    {
                        existing.item = RecentTrackItem {
                            track: track_item,
                            played_at_unix: entry.played_at_unix,
                            listened_secs: listened,
                        };
                        existing.last_seq = seq;
                    }
                }
                None => {
                    recent_map.insert(
                        vid.to_string(),
                        RecentAccumulator {
                            item: RecentTrackItem {
                                track: track_item,
                                played_at_unix: entry.played_at_unix,
                                listened_secs: listened,
                            },
                            last_seq: seq,
                        },
                    );
                }
            }
        }

        let artist_trimmed = entry.artist.trim();
        let artist_key = artist_trimmed.to_lowercase();
        if !is_generic_artist_placeholder(&artist_key) {
            let entry_thumb = entry.thumbnail_url.trim();
            match artist_map.get_mut(&artist_key) {
                Some(existing) => {
                    existing.play_count += 1;
                    existing.total_listened_secs += listened;
                    if entry.played_at_unix > existing.last_played_at
                        || (entry.played_at_unix == existing.last_played_at
                            && seq > existing.last_seq)
                    {
                        existing.artist = artist_trimmed.to_string();
                        existing.last_played_at = entry.played_at_unix;
                        existing.last_seq = seq;
                        if !entry_thumb.is_empty() {
                            existing.sample_thumbnail_url = entry_thumb.to_string();
                        }
                    } else if existing.sample_thumbnail_url.is_empty() && !entry_thumb.is_empty() {
                        existing.sample_thumbnail_url = entry_thumb.to_string();
                    }
                }
                None => {
                    artist_map.insert(
                        artist_key,
                        ArtistAccumulator {
                            artist: artist_trimmed.to_string(),
                            play_count: 1,
                            total_listened_secs: listened,
                            sample_thumbnail_url: entry_thumb.to_string(),
                            last_played_at: entry.played_at_unix,
                            last_seq: seq,
                        },
                    );
                }
            }
        }
    }

    let unique_tracks = track_map.len();
    let unique_artists = artist_map.len();

    let mut top_tracks: Vec<TopTrackStat> = track_map.into_values().collect();
    top_tracks.sort_by(|a, b| {
        b.play_count
            .cmp(&a.play_count)
            .then_with(|| b.total_listened_secs.total_cmp(&a.total_listened_secs))
            .then_with(|| b.last_played_at.cmp(&a.last_played_at))
            .then_with(|| a.track.video_id.cmp(&b.track.video_id))
    });
    top_tracks.truncate(MAX_TOP_TRACKS);

    let mut artist_accs: Vec<ArtistAccumulator> = artist_map.into_values().collect();
    artist_accs.sort_by(|a, b| {
        b.play_count
            .cmp(&a.play_count)
            .then_with(|| b.total_listened_secs.total_cmp(&a.total_listened_secs))
            .then_with(|| b.last_played_at.cmp(&a.last_played_at))
            .then_with(|| a.artist.cmp(&b.artist))
    });
    artist_accs.truncate(MAX_TOP_ARTISTS);
    let top_artists: Vec<TopArtistStat> = artist_accs
        .into_iter()
        .map(|acc| TopArtistStat {
            artist: acc.artist,
            play_count: acc.play_count,
            total_listened_secs: acc.total_listened_secs,
            sample_thumbnail_url: acc.sample_thumbnail_url,
        })
        .collect();

    let mut recent_accs: Vec<RecentAccumulator> = recent_map.into_values().collect();
    recent_accs.sort_by(|a, b| {
        b.item
            .played_at_unix
            .cmp(&a.item.played_at_unix)
            .then_with(|| b.last_seq.cmp(&a.last_seq))
    });
    recent_accs.truncate(MAX_RECENT_TRACKS);
    let recent_tracks: Vec<RecentTrackItem> = recent_accs.into_iter().map(|r| r.item).collect();

    ListeningStats {
        period: period.as_str().to_string(),
        total_plays,
        total_listened_secs,
        unique_tracks,
        unique_artists,
        top_tracks,
        top_artists,
        recent_tracks,
    }
}

/// Loads listening history from disk and computes stats for `period` using current wall-clock time.
pub fn get_listening_stats_for_period(period: StatsPeriod) -> ListeningStats {
    let entries = load_play_history();
    compute_listening_stats(&entries, period, current_unix_secs())
}

// ============================================================================
// 3. Local User Playlists (<app_data_dir>/local_playlists.json)
// ============================================================================

/// A user-managed local playlist persisted to `<app_data_dir>/local_playlists.json`.
/// IDs are always prefixed with `"LOCAL_"` so they never collide with YouTube IDs.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalPlaylist {
    pub id: String,
    pub title: String,
    pub tracks: Vec<TrackItem>,
    pub created_at_unix: u64,
}

impl PartialEq for LocalPlaylist {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
            && self.title == other.title
            && self.created_at_unix == other.created_at_unix
            && self.tracks.len() == other.tracks.len()
            && self.tracks.iter().zip(other.tracks.iter()).all(|(a, b)| {
                a.video_id == b.video_id
                    && a.title == b.title
                    && a.artist == b.artist
                    && a.album == b.album
                    && a.duration_text == b.duration_text
                    && a.duration_secs == b.duration_secs
                    && a.thumbnail_url == b.thumbnail_url
            })
    }
}

/// Resolves `<app_data_dir>/local_playlists.json`.
pub fn get_local_playlists_file_path() -> PathBuf {
    crate::persistence::get_app_data_dir().join("local_playlists.json")
}

/// Loads local playlists from a specific JSON file path, returning an empty list if absent or invalid.
pub fn load_local_playlists_from_path(path: &Path) -> Vec<LocalPlaylist> {
    let Ok(contents) = fs::read_to_string(path) else {
        return Vec::new();
    };
    serde_json::from_str::<Vec<LocalPlaylist>>(&contents).unwrap_or_default()
}

/// Loads local playlists from `<app_data_dir>/local_playlists.json`.
pub fn load_local_playlists() -> Vec<LocalPlaylist> {
    load_local_playlists_from_path(&get_local_playlists_file_path())
}

fn save_local_playlists_unlocked(path: &Path, playlists: &[LocalPlaylist]) -> Result<(), String> {
    let serialized = serde_json::to_vec(playlists)
        .map_err(|e| format!("Falha ao serializar playlists locais: {e}"))?;
    atomic_write_private_file(path, &serialized, "local_playlists")
}

/// Saves local playlists atomically to `path` with `0600` permissions on Unix.
pub fn save_local_playlists_to_path(path: &Path, playlists: &[LocalPlaylist]) -> Result<(), String> {
    let _write_guard = PLAYLISTS_WRITE_LOCK
        .get_or_init(|| Mutex::new(()))
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    save_local_playlists_unlocked(path, playlists)
}

/// Saves local playlists atomically to `<app_data_dir>/local_playlists.json`.
pub fn save_local_playlists(playlists: &[LocalPlaylist]) -> Result<(), String> {
    save_local_playlists_to_path(&get_local_playlists_file_path(), playlists)
}

/// Creates a new local playlist stored at `path`.
pub fn create_local_playlist_at_path(path: &Path, title: &str) -> Result<LocalPlaylist, String> {
    let trimmed = title.trim();
    if trimmed.is_empty() {
        return Err("O nome da playlist não pode estar vazio.".to_string());
    }
    if trimmed.chars().count() > MAX_LOCAL_PLAYLIST_TITLE_LEN {
        return Err(format!(
            "O nome da playlist excede o limite de {MAX_LOCAL_PLAYLIST_TITLE_LEN} caracteres."
        ));
    }

    let _write_guard = PLAYLISTS_WRITE_LOCK
        .get_or_init(|| Mutex::new(()))
        .lock()
        .unwrap_or_else(|e| e.into_inner());

    let mut playlists = load_local_playlists_from_path(path);
    let now_unix = current_unix_secs();

    let id = loop {
        let seq = LOCAL_PLAYLIST_SEQ.fetch_add(1, Ordering::Relaxed);
        let candidate = format!("LOCAL_{now_unix}_{seq}");
        if !playlists.iter().any(|p| p.id == candidate) {
            break candidate;
        }
    };

    let created = LocalPlaylist {
        id,
        title: trimmed.to_string(),
        tracks: Vec::new(),
        created_at_unix: now_unix,
    };
    playlists.push(created.clone());
    save_local_playlists_unlocked(path, &playlists)?;
    Ok(created)
}

/// Creates a new local playlist in `<app_data_dir>/local_playlists.json`.
pub fn create_local_playlist(title: &str) -> Result<LocalPlaylist, String> {
    create_local_playlist_at_path(&get_local_playlists_file_path(), title)
}

/// Adds a track to a local playlist at `path`, deduplicating by `video_id` and capping to 500 tracks.
pub fn add_track_to_local_playlist_at_path(
    path: &Path,
    playlist_id: &str,
    track: TrackItem,
) -> Result<LocalPlaylist, String> {
    let vid = track.video_id.trim();
    if vid.is_empty() {
        return Err("Faixa inválida: video_id vazio.".to_string());
    }

    let _write_guard = PLAYLISTS_WRITE_LOCK
        .get_or_init(|| Mutex::new(()))
        .lock()
        .unwrap_or_else(|e| e.into_inner());

    let mut playlists = load_local_playlists_from_path(path);
    let Some(playlist) = playlists.iter_mut().find(|p| p.id == playlist_id) else {
        return Err(format!("Playlist local '{playlist_id}' não encontrada."));
    };

    if playlist.tracks.iter().any(|t| t.video_id.trim() == vid) {
        return Ok(playlist.clone());
    }

    if playlist.tracks.len() >= MAX_LOCAL_PLAYLIST_TRACKS {
        return Err(format!(
            "A playlist local atingiu o limite máximo de {MAX_LOCAL_PLAYLIST_TRACKS} faixas."
        ));
    }

    playlist.tracks.push(track);
    let updated = playlist.clone();
    save_local_playlists_unlocked(path, &playlists)?;
    Ok(updated)
}

/// Adds a track to a local playlist in `<app_data_dir>/local_playlists.json`.
pub fn add_track_to_local_playlist(
    playlist_id: &str,
    track: TrackItem,
) -> Result<LocalPlaylist, String> {
    add_track_to_local_playlist_at_path(&get_local_playlists_file_path(), playlist_id, track)
}

/// Removes a track by `video_id` from a local playlist at `path`.
pub fn remove_track_from_local_playlist_at_path(
    path: &Path,
    playlist_id: &str,
    video_id: &str,
) -> Result<LocalPlaylist, String> {
    let target_vid = video_id.trim();

    let _write_guard = PLAYLISTS_WRITE_LOCK
        .get_or_init(|| Mutex::new(()))
        .lock()
        .unwrap_or_else(|e| e.into_inner());

    let mut playlists = load_local_playlists_from_path(path);
    let Some(playlist) = playlists.iter_mut().find(|p| p.id == playlist_id) else {
        return Err(format!("Playlist local '{playlist_id}' não encontrada."));
    };

    playlist.tracks.retain(|t| t.video_id.trim() != target_vid);
    let updated = playlist.clone();
    save_local_playlists_unlocked(path, &playlists)?;
    Ok(updated)
}

/// Removes a track by `video_id` from a local playlist in `<app_data_dir>/local_playlists.json`.
pub fn remove_track_from_local_playlist(
    playlist_id: &str,
    video_id: &str,
) -> Result<LocalPlaylist, String> {
    remove_track_from_local_playlist_at_path(&get_local_playlists_file_path(), playlist_id, video_id)
}

/// Deletes a local playlist by `playlist_id` from `path` and returns the remaining playlists.
pub fn delete_local_playlist_at_path(
    path: &Path,
    playlist_id: &str,
) -> Result<Vec<LocalPlaylist>, String> {
    let _write_guard = PLAYLISTS_WRITE_LOCK
        .get_or_init(|| Mutex::new(()))
        .lock()
        .unwrap_or_else(|e| e.into_inner());

    let mut playlists = load_local_playlists_from_path(path);
    let before_len = playlists.len();
    playlists.retain(|p| p.id != playlist_id);
    if playlists.len() == before_len {
        return Err(format!("Playlist local '{playlist_id}' não encontrada."));
    }

    save_local_playlists_unlocked(path, &playlists)?;
    Ok(playlists)
}

/// Deletes a local playlist by `playlist_id` from `<app_data_dir>/local_playlists.json`.
pub fn delete_local_playlist(playlist_id: &str) -> Result<Vec<LocalPlaylist>, String> {
    delete_local_playlist_at_path(&get_local_playlists_file_path(), playlist_id)
}

/// Converts a `LocalPlaylist` into a frontend-compatible `PlaylistItem`.
pub fn local_playlist_to_item(pl: &LocalPlaylist) -> PlaylistItem {
    let count = pl.tracks.len();
    let track_count_text = if count == 1 {
        "1 música".to_string()
    } else {
        format!("{count} músicas")
    };
    let thumbnail_url = pl
        .tracks
        .first()
        .map(|t| t.thumbnail_url.clone())
        .unwrap_or_default();

    PlaylistItem {
        playlist_id: pl.id.clone(),
        title: pl.title.clone(),
        subtitle: "Playlist local".to_string(),
        track_count_text,
        thumbnail_url,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    static TEST_DIR_SEQ: AtomicU64 = AtomicU64::new(0);

    struct TempTestDir(PathBuf);

    impl TempTestDir {
        fn new(label: &str) -> Self {
            let seq = TEST_DIR_SEQ.fetch_add(1, Ordering::Relaxed);
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let dir = std::env::temp_dir().join(format!(
                "ytmusic_history_test_{label}_{}_{}_{}",
                std::process::id(),
                nanos,
                seq
            ));
            fs::create_dir_all(&dir).expect("create temp test dir");
            Self(dir)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempTestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn sample_track(id: &str, artist: &str) -> TrackItem {
        TrackItem {
            video_id: id.to_string(),
            title: format!("Track {id}"),
            artist: artist.to_string(),
            album: "Album".to_string(),
            duration_text: "3:20".to_string(),
            duration_secs: 200.0,
            thumbnail_url: format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg"),
        }
    }

    fn sample_entry(
        played_at_unix: u64,
        video_id: &str,
        artist: &str,
        listened_secs: f64,
    ) -> PlayHistoryEntry {
        PlayHistoryEntry {
            played_at_unix,
            video_id: video_id.to_string(),
            title: format!("Title {video_id}"),
            artist: artist.to_string(),
            album: "Album".to_string(),
            thumbnail_url: format!("https://i.ytimg.com/vi/{video_id}/hqdefault.jpg"),
            duration_secs: 200.0,
            listened_secs,
        }
    }

    #[test]
    fn test_should_count_play_thresholds() {
        // Normal track (200s): threshold = min(30, 100) = 30s
        assert!(!should_count_play(0.0, 200.0));
        assert!(!should_count_play(4.9, 200.0));
        assert!(!should_count_play(29.99, 200.0));
        assert!(should_count_play(30.0, 200.0));
        assert!(should_count_play(150.0, 200.0));

        // Short track (20s): threshold = min(30, 10) = 10s
        assert!(!should_count_play(9.9, 20.0));
        assert!(should_count_play(10.0, 20.0));
        assert!(should_count_play(18.0, 20.0));

        // Ultra-short track (8s): threshold = 5s
        assert!(!should_count_play(4.9, 8.0));
        assert!(should_count_play(5.0, 8.0));
        assert!(should_count_play(8.0, 8.0));

        // Unknown / zero duration: threshold = 5s, below 5s always false
        assert!(!should_count_play(4.5, 0.0));
        assert!(should_count_play(5.0, 0.0));

        // Non-finite guards
        assert!(!should_count_play(f64::NAN, 200.0));
        assert!(!should_count_play(f64::INFINITY, 200.0));
        assert!(!should_count_play(-10.0, 200.0));
    }

    #[test]
    fn test_stats_period_parsing_and_strings() {
        assert_eq!(StatsPeriod::from_str_lossy("today"), StatsPeriod::Today);
        assert_eq!(StatsPeriod::from_str_lossy(" TODAY "), StatsPeriod::Today);
        assert_eq!(StatsPeriod::from_str_lossy("week"), StatsPeriod::Week);
        assert_eq!(StatsPeriod::from_str_lossy("weekly"), StatsPeriod::Week);
        assert_eq!(StatsPeriod::from_str_lossy("month"), StatsPeriod::Month);
        assert_eq!(StatsPeriod::from_str_lossy("Monthly"), StatsPeriod::Month);
        assert_eq!(StatsPeriod::from_str_lossy("all"), StatsPeriod::All);
        assert_eq!(StatsPeriod::from_str_lossy("anything_else"), StatsPeriod::All);

        assert_eq!(StatsPeriod::Today.as_str(), "today");
        assert_eq!(StatsPeriod::Week.as_str(), "week");
        assert_eq!(StatsPeriod::Month.as_str(), "month");
        assert_eq!(StatsPeriod::All.as_str(), "all");
    }

    #[test]
    fn test_compute_listening_stats_windows_ranking_and_dedup() {
        let now: u64 = 1_800_000_000;
        let entries = vec![
            // 45 days ago -> only All
            sample_entry(now - 45 * SECS_PER_DAY, "old_track", "Old Band", 180.0),
            // 10 days ago -> Month & All, NOT Week
            sample_entry(now - 10 * SECS_PER_DAY, "month_track", "Month Artist", 120.0),
            // 6 days ago -> Week, Month, All (NOT Today)
            sample_entry(now - 6 * SECS_PER_DAY, "week_track", "daft punk", 150.0),
            // 2 hours ago -> Today, Week, Month, All (same artist, newer casing!)
            sample_entry(now - 7_200, "today_a", "Daft Punk", 200.0),
            // 1 hour ago -> Today, repeat of today_a with fresher title
            PlayHistoryEntry {
                played_at_unix: now - 3_600,
                video_id: "today_a".to_string(),
                title: "Fresh Title today_a".to_string(),
                artist: "  Daft Punk ".to_string(),
                album: "Discovery".to_string(),
                thumbnail_url: "https://i.ytimg.com/vi/today_a/maxresdefault.jpg".to_string(),
                duration_secs: 200.0,
                listened_secs: 190.0,
            },
            // 30 mins ago -> Today, generic placeholder artist ignored from top_artists
            sample_entry(now - 1_800, "generic_vid", "YouTube Music", 60.0),
        ];

        // Today window (24h): today_a (x2) + generic_vid (x1) = 3 plays
        let today = compute_listening_stats(&entries, StatsPeriod::Today, now);
        assert_eq!(today.period, "today");
        assert_eq!(today.total_plays, 3);
        assert!((today.total_listened_secs - 450.0).abs() < 1e-6);
        assert_eq!(today.unique_tracks, 2);
        assert_eq!(today.unique_artists, 1); // generic "YouTube Music" excluded
        assert_eq!(today.top_tracks[0].track.video_id, "today_a");
        assert_eq!(today.top_tracks[0].play_count, 2);
        assert_eq!(today.top_tracks[0].track.title, "Fresh Title today_a");
        assert_eq!(today.top_artists[0].artist, "Daft Punk");
        assert_eq!(today.top_artists[0].play_count, 2);
        // Recent tracks deduplicated and ordered newest first
        let recent_ids: Vec<&str> = today
            .recent_tracks
            .iter()
            .map(|r| r.track.video_id.as_str())
            .collect();
        assert_eq!(recent_ids, vec!["generic_vid", "today_a"]);

        // Week window (7d): includes 6d ago + Today = 4 plays; excludes 10d and 45d
        let week = compute_listening_stats(&entries, StatsPeriod::Week, now);
        assert_eq!(week.total_plays, 4);
        assert_eq!(week.unique_tracks, 3);
        assert_eq!(week.unique_artists, 1); // "daft punk" + "Daft Punk" merged case-insensitively
        assert_eq!(week.top_artists[0].artist, "Daft Punk");
        assert_eq!(week.top_artists[0].play_count, 3);
        assert!((week.top_artists[0].total_listened_secs - 540.0).abs() < 1e-6);
        assert!(week
            .top_tracks
            .iter()
            .all(|t| t.track.video_id != "month_track" && t.track.video_id != "old_track"));

        // Month window (30d): includes 10d ago, excludes 45d ago = 5 plays
        let month = compute_listening_stats(&entries, StatsPeriod::Month, now);
        assert_eq!(month.total_plays, 5);
        assert!(month
            .top_tracks
            .iter()
            .any(|t| t.track.video_id == "month_track"));
        assert!(month
            .top_tracks
            .iter()
            .all(|t| t.track.video_id != "old_track"));

        // All window: includes everything = 6 plays
        let all = compute_listening_stats(&entries, StatsPeriod::All, now);
        assert_eq!(all.total_plays, 6);
        assert_eq!(all.unique_tracks, 5);
        assert_eq!(all.unique_artists, 3); // Daft Punk, Month Artist, Old Band
        assert_eq!(all.top_tracks[0].track.video_id, "today_a");
        assert_eq!(all.top_artists[0].artist, "Daft Punk");
        assert_eq!(all.top_artists[0].play_count, 3);
    }

    #[test]
    fn test_compute_listening_stats_exact_cutoff_boundary() {
        let now: u64 = 1_800_000_000;
        let entries = vec![
            sample_entry(now - 7 * SECS_PER_DAY, "exact_week", "Artist A", 100.0),
            sample_entry(now - 7 * SECS_PER_DAY - 1, "just_outside_week", "Artist B", 100.0),
        ];

        let week = compute_listening_stats(&entries, StatsPeriod::Week, now);
        assert_eq!(week.total_plays, 1);
        assert_eq!(week.top_tracks.len(), 1);
        assert_eq!(week.top_tracks[0].track.video_id, "exact_week");
    }

    #[test]
    fn test_jsonl_append_load_malformed_clear_and_permissions() {
        let tmp = TempTestDir::new("jsonl");
        let history_path = tmp.path().join("listening_history.jsonl");

        let e1 = sample_entry(1_700_000_001, "vid_1", "Kavinsky", 180.0);
        let e2 = sample_entry(1_700_000_050, "vid_2", "Queen", 210.0);

        append_play_event_to_path(&history_path, &e1).expect("append e1");
        append_play_event_to_path(&history_path, &e2).expect("append e2");

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&history_path)
                .expect("metadata")
                .permissions()
                .mode()
                & 0o777;
            assert_eq!(mode, 0o600, "history file must have 0600 permissions");
        }

        // Inject blank and malformed JSON lines directly into the file
        {
            let mut file = OpenOptions::new()
                .append(true)
                .open(&history_path)
                .expect("open for corruption test");
            writeln!(file, "").unwrap();
            writeln!(file, "{{not valid json at all").unwrap();
            writeln!(file, "   ").unwrap();
        }
        let e3 = sample_entry(1_700_000_100, "vid_3", "The Weeknd", 95.0);
        append_play_event_to_path(&history_path, &e3).expect("append e3");

        let loaded = load_play_history_from_path(&history_path);
        assert_eq!(loaded, vec![e1, e2, e3]);

        // Test compaction keeps only the most recent N entries when size cap exceeded
        let e4 = sample_entry(1_700_000_200, "vid_4", "Daft Punk", 120.0);
        append_play_event_to_path_with_limits(&history_path, &e4, 10, 2)
            .expect("append with compaction");
        let compacted = load_play_history_from_path(&history_path);
        assert_eq!(compacted.len(), 2);
        assert_eq!(compacted[0].video_id, "vid_3");
        assert_eq!(compacted[1].video_id, "vid_4");

        // Clear removes file cleanly and is idempotent
        clear_play_history_at_path(&history_path).expect("clear history");
        assert!(!history_path.exists());
        assert!(load_play_history_from_path(&history_path).is_empty());
        clear_play_history_at_path(&history_path).expect("idempotent clear");
    }

    #[test]
    fn test_local_playlists_full_lifecycle_and_permissions() {
        let tmp = TempTestDir::new("playlists");
        let playlists_path = tmp.path().join("local_playlists.json");

        // Reject invalid titles
        assert!(create_local_playlist_at_path(&playlists_path, "").is_err());
        assert!(create_local_playlist_at_path(&playlists_path, "    ").is_err());
        let too_long = "a".repeat(MAX_LOCAL_PLAYLIST_TITLE_LEN + 1);
        assert!(create_local_playlist_at_path(&playlists_path, &too_long).is_err());

        // Create playlist
        let pl = create_local_playlist_at_path(&playlists_path, "  Gaming Mix  ")
            .expect("create playlist");
        assert!(pl.id.starts_with("LOCAL_"));
        assert_eq!(pl.title, "Gaming Mix");
        assert!(pl.tracks.is_empty());

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&playlists_path)
                .expect("metadata")
                .permissions()
                .mode()
                & 0o777;
            assert_eq!(mode, 0o600, "local_playlists.json must have 0600 permissions");
        }

        // Add tracks and verify duplicate prevention
        let t1 = sample_track("vid_aaa", "Kavinsky");
        let t2 = sample_track("vid_bbb", "Queen");

        let updated = add_track_to_local_playlist_at_path(&playlists_path, &pl.id, t1.clone())
            .expect("add t1");
        assert_eq!(updated.tracks.len(), 1);

        let deduped = add_track_to_local_playlist_at_path(&playlists_path, &pl.id, t1.clone())
            .expect("duplicate t1 should not error or duplicate");
        assert_eq!(deduped.tracks.len(), 1);

        let updated = add_track_to_local_playlist_at_path(&playlists_path, &pl.id, t2.clone())
            .expect("add t2");
        assert_eq!(updated.tracks.len(), 2);

        // Verify conversion to frontend PlaylistItem
        let item = local_playlist_to_item(&updated);
        assert_eq!(item.playlist_id, updated.id);
        assert_eq!(item.title, "Gaming Mix");
        assert_eq!(item.subtitle, "Playlist local");
        assert_eq!(item.track_count_text, "2 músicas");
        assert_eq!(item.thumbnail_url, t1.thumbnail_url);

        // Remove track
        let after_remove =
            remove_track_from_local_playlist_at_path(&playlists_path, &pl.id, "vid_aaa")
                .expect("remove t1");
        assert_eq!(after_remove.tracks.len(), 1);
        assert_eq!(after_remove.tracks[0].video_id, "vid_bbb");
        assert_eq!(local_playlist_to_item(&after_remove).track_count_text, "1 música");

        // Reload from disk matches
        let loaded = load_local_playlists_from_path(&playlists_path);
        assert_eq!(loaded, vec![after_remove]);

        // Delete playlist
        let remaining =
            delete_local_playlist_at_path(&playlists_path, &pl.id).expect("delete playlist");
        assert!(remaining.is_empty());
        assert!(load_local_playlists_from_path(&playlists_path).is_empty());

        // Deleting non-existent playlist fails cleanly
        assert!(delete_local_playlist_at_path(&playlists_path, &pl.id).is_err());
    }

    #[test]
    fn test_compute_listening_stats_tie_breakers_and_caps() {
        let now: u64 = 1_800_000_000;
        let mut entries = Vec::new();

        // Two tracks with identical play_count (2), different total_listened_secs
        entries.push(sample_entry(now - 500, "shorter_listen", "Artist Tie", 40.0));
        entries.push(sample_entry(now - 400, "shorter_listen", "Artist Tie", 40.0));
        entries.push(sample_entry(now - 600, "longer_listen", "Artist Tie", 120.0));
        entries.push(sample_entry(now - 300, "longer_listen", "Artist Tie", 120.0));

        // 55 distinct tracks & artists to verify caps (50 top_tracks, 20 top_artists, 30 recent_tracks)
        for i in 0..55u64 {
            entries.push(sample_entry(
                now - 10_000 + i,
                &format!("cap_vid_{i:02}"),
                &format!("Cap Artist {i:02}"),
                60.0,
            ));
        }

        let stats = compute_listening_stats(&entries, StatsPeriod::All, now);
        assert_eq!(stats.unique_tracks, 57);
        assert_eq!(stats.unique_artists, 56);
        assert_eq!(stats.top_tracks.len(), MAX_TOP_TRACKS);
        assert_eq!(stats.top_artists.len(), MAX_TOP_ARTISTS);
        assert_eq!(stats.recent_tracks.len(), MAX_RECENT_TRACKS);
        assert_eq!(stats.top_tracks[0].track.video_id, "longer_listen");
        assert_eq!(stats.top_tracks[1].track.video_id, "shorter_listen");
    }

    #[test]
    fn test_local_playlist_enforces_500_track_cap() {
        let tmp = TempTestDir::new("playlist_cap");
        let playlists_path = tmp.path().join("local_playlists.json");

        let mut pl = create_local_playlist_at_path(&playlists_path, "Mega Playlist")
            .expect("create playlist");
        pl.tracks = (0..MAX_LOCAL_PLAYLIST_TRACKS)
            .map(|i| sample_track(&format!("vid_{i:04}"), "Artist"))
            .collect();
        save_local_playlists_to_path(&playlists_path, &[pl.clone()]).expect("seed 500 tracks");

        // Duplicate existing track still succeeds idempotently
        let dup_ok = add_track_to_local_playlist_at_path(
            &playlists_path,
            &pl.id,
            sample_track("vid_0000", "Artist"),
        )
        .expect("duplicate existing track should stay ok");
        assert_eq!(dup_ok.tracks.len(), MAX_LOCAL_PLAYLIST_TRACKS);

        // Adding a 501st distinct track is rejected
        let overflow = add_track_to_local_playlist_at_path(
            &playlists_path,
            &pl.id,
            sample_track("vid_overflow", "Artist"),
        );
        assert!(overflow.is_err());
    }

    #[test]
    fn test_upsert_play_event_updates_listened_secs_without_duplicating_play_count() {
        let tmp = TempTestDir::new("upsert_update");
        let history_path = tmp.path().join("listening_history.jsonl");
        let ts: u64 = 1_750_000_000;

        let initial = PlayHistoryEntry {
            played_at_unix: ts,
            video_id: "vid_full".to_string(),
            title: String::new(),
            artist: String::new(),
            album: "Album".to_string(),
            thumbnail_url: String::new(),
            duration_secs: 0.0,
            listened_secs: 30.0,
        };
        assert_eq!(
            upsert_play_event_to_path(&history_path, &initial).expect("initial upsert"),
            true
        );

        let mid = PlayHistoryEntry {
            played_at_unix: ts,
            video_id: "vid_full".to_string(),
            title: "Full Track".to_string(),
            artist: "Daft Punk".to_string(),
            album: "Album".to_string(),
            thumbnail_url: "https://i.ytimg.com/vi/vid_full/hqdefault.jpg".to_string(),
            duration_secs: 215.0,
            listened_secs: 120.0,
        };
        assert_eq!(
            upsert_play_event_to_path(&history_path, &mid).expect("mid upsert"),
            true
        );

        let final_entry = PlayHistoryEntry {
            listened_secs: 215.0,
            ..mid.clone()
        };
        assert_eq!(
            upsert_play_event_to_path(&history_path, &final_entry).expect("final upsert"),
            true
        );

        let loaded = load_play_history_from_path(&history_path);
        assert_eq!(loaded.len(), 1, "upsert must not duplicate the play entry");
        assert!((loaded[0].listened_secs - 215.0).abs() < 1e-6);
        assert!((loaded[0].duration_secs - 215.0).abs() < 1e-6);
        assert_eq!(loaded[0].title, "Full Track");
        assert_eq!(loaded[0].artist, "Daft Punk");
        assert_eq!(
            loaded[0].thumbnail_url,
            "https://i.ytimg.com/vi/vid_full/hqdefault.jpg"
        );

        let stats = compute_listening_stats(&loaded, StatsPeriod::All, ts + 60);
        assert_eq!(stats.total_plays, 1);
        assert!((stats.total_listened_secs - 215.0).abs() < 1e-6);

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&history_path)
                .expect("metadata")
                .permissions()
                .mode()
                & 0o777;
            assert_eq!(
                mode, 0o600,
                "upserted history file must preserve 0600 permissions"
            );
        }
    }

    #[test]
    fn test_upsert_play_event_is_monotonic_against_out_of_order_writes() {
        let tmp = TempTestDir::new("upsert_monotonic");
        let history_path = tmp.path().join("listening_history.jsonl");
        let ts: u64 = 1_750_000_100;

        let final_write = sample_entry(ts, "vid_mono", "Kavinsky", 215.0);
        let stale_write = sample_entry(ts, "vid_mono", "Kavinsky", 30.0);

        assert!(upsert_play_event_to_path(&history_path, &final_write).expect("write 215s"));
        assert!(upsert_play_event_to_path(&history_path, &stale_write).expect("stale 30s"));

        let loaded = load_play_history_from_path(&history_path);
        assert_eq!(loaded.len(), 1);
        assert!(
            (loaded[0].listened_secs - 215.0).abs() < 1e-6,
            "stale smaller write must never overwrite a larger listened_secs"
        );
    }

    #[test]
    fn test_upsert_play_event_if_aborts_when_guard_is_false_after_clear() {
        let tmp = TempTestDir::new("upsert_guard");
        let history_path = tmp.path().join("listening_history.jsonl");
        let ts: u64 = 1_750_000_200;

        let entry = sample_entry(ts, "vid_cleared", "Queen", 60.0);
        assert!(upsert_play_event_to_path(&history_path, &entry).expect("seed entry"));
        assert!(history_path.exists());

        clear_play_history_at_path(&history_path).expect("clear history");
        assert!(!history_path.exists());

        let stale_flush = sample_entry(ts, "vid_cleared", "Queen", 120.0);
        let written = upsert_play_event_to_path_if(&history_path, &stale_flush, || false)
            .expect("guarded upsert should succeed cleanly with false");
        assert!(!written, "guarded upsert must return Ok(false)");
        assert!(
            !history_path.exists(),
            "aborted upsert must never recreate a cleared history file"
        );
    }

    #[test]
    fn test_upsert_play_event_keeps_distinct_plays_of_same_track_separate() {
        let tmp = TempTestDir::new("upsert_distinct");
        let history_path = tmp.path().join("listening_history.jsonl");
        let ts1: u64 = 1_750_000_300;
        let ts2: u64 = 1_750_000_600;

        let play1_start = sample_entry(ts1, "vid_repeat", "Daft Punk", 30.0);
        let play1_end = sample_entry(ts1, "vid_repeat", "Daft Punk", 180.0);
        let play2_start = sample_entry(ts2, "vid_repeat", "Daft Punk", 30.0);
        let play2_end = sample_entry(ts2, "vid_repeat", "Daft Punk", 150.0);

        upsert_play_event_to_path(&history_path, &play1_start).expect("play1 start");
        upsert_play_event_to_path(&history_path, &play1_end).expect("play1 end");
        upsert_play_event_to_path(&history_path, &play2_start).expect("play2 start");
        upsert_play_event_to_path(&history_path, &play2_end).expect("play2 end");

        let loaded = load_play_history_from_path(&history_path);
        assert_eq!(loaded.len(), 2);
        assert!((loaded[0].listened_secs - 180.0).abs() < 1e-6);
        assert!((loaded[1].listened_secs - 150.0).abs() < 1e-6);

        let stats = compute_listening_stats(&loaded, StatsPeriod::All, ts2 + 60);
        assert_eq!(stats.total_plays, 2);
        assert!((stats.total_listened_secs - 330.0).abs() < 1e-6);
    }
}
