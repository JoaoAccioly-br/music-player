use crate::innertube::TrackItem;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

pub const MAX_PERSISTED_QUEUE: usize = 300;

static PERSIST_WRITE_LOCK: OnceLock<Mutex<()>> = OnceLock::new();
static PERSIST_TMP_SEQ: AtomicU64 = AtomicU64::new(0);

fn default_language() -> String {
    "en".to_string()
}

/// Lightweight player session persisted to `<app_data_dir>/player_session.json`
/// with strict `0600` file permissions on Unix.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersistedSession {
    pub volume: f32,
    pub repeat_mode: String,
    pub autoplay_radio: bool,
    pub low_ram_no_images: bool,
    pub theme: String,
    #[serde(default = "default_language")]
    pub language: String,
    pub queue: Vec<TrackItem>,
    pub queue_index: usize,
    #[serde(default)]
    pub liked_tracks: Vec<TrackItem>,
}

impl Default for PersistedSession {
    fn default() -> Self {
        Self {
            volume: 0.8,
            repeat_mode: "off".to_string(),
            autoplay_radio: true,
            low_ram_no_images: false,
            theme: "dark".to_string(),
            language: "en".to_string(),
            queue: Vec::new(),
            queue_index: 0,
            liked_tracks: Vec::new(),
        }
    }
}

/// Resolves the cross-platform application local data directory:
/// - Linux/BSD: `$XDG_DATA_HOME/com.ytmusic.rust` (or `~/.local/share/com.ytmusic.rust`)
/// - Windows: `%LOCALAPPDATA%\com.ytmusic.rust` (or `%APPDATA%\com.ytmusic.rust`)
/// - macOS: `~/Library/Application Support/com.ytmusic.rust`
pub fn get_app_data_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
            if !local_app_data.trim().is_empty() {
                return PathBuf::from(local_app_data).join("com.ytmusic.rust");
            }
        }
        if let Ok(app_data) = std::env::var("APPDATA") {
            if !app_data.trim().is_empty() {
                return PathBuf::from(app_data).join("com.ytmusic.rust");
            }
        }
        if let Ok(profile) = std::env::var("USERPROFILE") {
            if !profile.trim().is_empty() {
                return PathBuf::from(profile)
                    .join("AppData")
                    .join("Local")
                    .join("com.ytmusic.rust");
            }
        }
        if let Ok(home) = std::env::var("HOME") {
            if !home.trim().is_empty() {
                return PathBuf::from(home)
                    .join(".local")
                    .join("share")
                    .join("com.ytmusic.rust");
            }
        }
        return std::env::temp_dir().join("com.ytmusic.rust");
    }

    #[cfg(target_os = "macos")]
    {
        if let Ok(home) = std::env::var("HOME") {
            if !home.trim().is_empty() {
                return PathBuf::from(home)
                    .join("Library")
                    .join("Application Support")
                    .join("com.ytmusic.rust");
            }
        }
        return std::env::temp_dir().join("com.ytmusic.rust");
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if let Ok(xdg_data) = std::env::var("XDG_DATA_HOME") {
            if !xdg_data.trim().is_empty() {
                return PathBuf::from(xdg_data).join("com.ytmusic.rust");
            }
        }
        if let Ok(home) = std::env::var("HOME") {
            if !home.trim().is_empty() {
                return PathBuf::from(home)
                    .join(".local")
                    .join("share")
                    .join("com.ytmusic.rust");
            }
        }
        PathBuf::from(".")
            .join(".local")
            .join("share")
            .join("com.ytmusic.rust")
    }
}

/// Resolves `<app_data_dir>/player_session.json`.
pub fn get_session_file_path() -> PathBuf {
    get_app_data_dir().join("player_session.json")
}

/// Normalizes and clamps persisted session fields to valid bounds and defaults.
pub fn normalize_persisted_session(mut session: PersistedSession) -> PersistedSession {
    session.volume = session.volume.clamp(0.0, 1.0);
    session.repeat_mode = match session.repeat_mode.trim().to_lowercase().as_str() {
        "all" => "all".to_string(),
        "one" => "one".to_string(),
        _ => "off".to_string(),
    };
    session.theme = match session.theme.trim().to_lowercase().as_str() {
        "light" => "light".to_string(),
        _ => "dark".to_string(),
    };
    session.language = match session.language.trim().to_lowercase().as_str() {
        "pt" => "pt".to_string(),
        _ => "en".to_string(),
    };
    if !session.queue.is_empty() && session.queue_index >= session.queue.len() {
        session.queue_index = 0;
    }
    if session.queue.len() > MAX_PERSISTED_QUEUE {
        let excess = session.queue.len() - MAX_PERSISTED_QUEUE;
        let drain_from_front = excess.min(session.queue_index);
        if drain_from_front > 0 {
            session.queue.drain(0..drain_from_front);
            session.queue_index -= drain_from_front;
        }
        if session.queue.len() > MAX_PERSISTED_QUEUE {
            session.queue.truncate(MAX_PERSISTED_QUEUE);
        }
        if session.queue_index >= session.queue.len() {
            session.queue_index = session.queue.len().saturating_sub(1);
        }
    }
    let mut seen_liked = HashSet::new();
    session.liked_tracks.retain(|track| {
        let vid = track.video_id.trim();
        !vid.is_empty() && seen_liked.insert(vid.to_string())
    });
    if session.liked_tracks.len() > 500 {
        session.liked_tracks.truncate(500);
    }
    session
}

/// Loads the persisted player session from `<app_data_dir>/player_session.json` if present and valid.
pub fn load_persisted_session() -> Option<PersistedSession> {
    let path = get_session_file_path();
    let contents = fs::read_to_string(&path).ok()?;
    let session = serde_json::from_str::<PersistedSession>(&contents).ok()?;
    Some(normalize_persisted_session(session))
}

/// Saves `PersistedSession` atomically and serialized to `<app_data_dir>/player_session.json`
/// with `0700` directory and `0600` file permissions on Unix.
pub fn save_persisted_session(session: &PersistedSession) {
    let _write_guard = PERSIST_WRITE_LOCK
        .get_or_init(|| Mutex::new(()))
        .lock()
        .unwrap_or_else(|e| e.into_inner());

    let path = get_session_file_path();
    let Some(parent) = path.parent() else {
        return;
    };
    if fs::create_dir_all(parent).is_err() {
        return;
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(parent, fs::Permissions::from_mode(0o700));
    }

    let Ok(serialized) = serde_json::to_string(session) else {
        return;
    };

    let seq = PERSIST_TMP_SEQ.fetch_add(1, Ordering::Relaxed) as u128;
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0)
        .wrapping_add(seq);
    let tmp_path = parent.join(format!(
        "player_session.{}.{}.tmp",
        std::process::id(),
        nanos
    ));

    let write_ok = {
        #[cfg(unix)]
        {
            use std::fs::OpenOptions;
            use std::io::Write;
            use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
            match OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&tmp_path)
            {
                Ok(mut file) => {
                    let perm_ok = file
                        .set_permissions(fs::Permissions::from_mode(0o600))
                        .is_ok();
                    let data_ok =
                        file.write_all(serialized.as_bytes()).is_ok() && file.sync_all().is_ok();
                    perm_ok && data_ok
                }
                Err(_) => false,
            }
        }

        #[cfg(not(unix))]
        {
            use std::fs::OpenOptions;
            use std::io::Write;
            match OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(true)
                .open(&tmp_path)
            {
                Ok(mut file) => {
                    file.write_all(serialized.as_bytes()).is_ok() && file.sync_all().is_ok()
                }
                Err(_) => false,
            }
        }
    };

    if !write_ok {
        let _ = fs::remove_file(&tmp_path);
        return;
    }

    #[cfg(windows)]
    {
        if fs::rename(&tmp_path, &path).is_err() {
            let _ = fs::remove_file(&path);
            if fs::rename(&tmp_path, &path).is_err() {
                let _ = fs::remove_file(&tmp_path);
            }
        }
    }

    #[cfg(not(windows))]
    {
        if fs::rename(&tmp_path, &path).is_err() {
            let _ = fs::remove_file(&tmp_path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_track(id: &str) -> TrackItem {
        TrackItem {
            video_id: id.to_string(),
            title: format!("Title {id}"),
            artist: "Artist".to_string(),
            album: "Album".to_string(),
            duration_text: "3:00".to_string(),
            duration_secs: 180.0,
            thumbnail_url: format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg"),
        }
    }

    #[test]
    fn test_persisted_session_default_values() {
        let def = PersistedSession::default();
        assert!((def.volume - 0.8).abs() < f32::EPSILON);
        assert_eq!(def.repeat_mode, "off");
        assert!(def.autoplay_radio);
        assert!(!def.low_ram_no_images);
        assert_eq!(def.theme, "dark");
        assert_eq!(def.language, "en");
        assert!(def.queue.is_empty());
        assert_eq!(def.queue_index, 0);
        assert!(def.liked_tracks.is_empty());
    }

    #[test]
    fn test_normalize_persisted_session_clamps_volume() {
        let low = normalize_persisted_session(PersistedSession {
            volume: -0.75,
            ..Default::default()
        });
        assert_eq!(low.volume, 0.0);

        let high = normalize_persisted_session(PersistedSession {
            volume: 3.25,
            ..Default::default()
        });
        assert_eq!(high.volume, 1.0);

        let valid = normalize_persisted_session(PersistedSession {
            volume: 0.42,
            ..Default::default()
        });
        assert!((valid.volume - 0.42).abs() < 1e-6);
    }

    #[test]
    fn test_normalize_persisted_session_normalizes_repeat_mode_and_theme() {
        let s1 = normalize_persisted_session(PersistedSession {
            repeat_mode: "  ALL ".to_string(),
            theme: " LiGhT  ".to_string(),
            language: "PT ".to_string(),
            ..Default::default()
        });
        assert_eq!(s1.repeat_mode, "all");
        assert_eq!(s1.theme, "light");
        assert_eq!(s1.language, "pt");

        let s2 = normalize_persisted_session(PersistedSession {
            repeat_mode: "One".to_string(),
            theme: "DARK".to_string(),
            language: " EN ".to_string(),
            ..Default::default()
        });
        assert_eq!(s2.repeat_mode, "one");
        assert_eq!(s2.theme, "dark");
        assert_eq!(s2.language, "en");

        let s3 = normalize_persisted_session(PersistedSession {
            repeat_mode: "shuffle_forever".to_string(),
            theme: "solarized".to_string(),
            language: "es".to_string(),
            ..Default::default()
        });
        assert_eq!(s3.repeat_mode, "off");
        assert_eq!(s3.theme, "dark");
        assert_eq!(s3.language, "en");
    }

    #[test]
    fn test_normalize_persisted_session_resets_out_of_bounds_queue_index() {
        let queue = vec![sample_track("vid00000001"), sample_track("vid00000002")];

        let out_of_bounds = normalize_persisted_session(PersistedSession {
            queue: queue.clone(),
            queue_index: 2,
            ..Default::default()
        });
        assert_eq!(out_of_bounds.queue_index, 0);

        let way_out = normalize_persisted_session(PersistedSession {
            queue: queue.clone(),
            queue_index: 99,
            ..Default::default()
        });
        assert_eq!(way_out.queue_index, 0);

        let valid_idx = normalize_persisted_session(PersistedSession {
            queue,
            queue_index: 1,
            ..Default::default()
        });
        assert_eq!(valid_idx.queue_index, 1);

        let empty_queue = normalize_persisted_session(PersistedSession {
            queue: Vec::new(),
            queue_index: 4,
            ..Default::default()
        });
        assert_eq!(empty_queue.queue_index, 4);
    }

    #[test]
    fn test_normalize_persisted_session_caps_queue_preserving_active_track() {
        let queue: Vec<TrackItem> = (0..350)
            .map(|i| sample_track(&format!("vid{i:08}")))
            .collect();
        let active_id = queue[320].video_id.clone();

        let normalized = normalize_persisted_session(PersistedSession {
            queue,
            queue_index: 320,
            ..Default::default()
        });
        assert_eq!(normalized.queue.len(), MAX_PERSISTED_QUEUE);
        assert_eq!(normalized.queue[normalized.queue_index].video_id, active_id);
        assert_eq!(normalized.queue_index, 270);
    }

    #[test]
    fn test_persisted_session_backwards_compatible_without_liked_tracks_and_dedup() {
        let legacy_json = r#"{
            "volume": 0.65,
            "repeat_mode": "one",
            "autoplay_radio": false,
            "low_ram_no_images": true,
            "theme": "light",
            "queue": [],
            "queue_index": 0
        }"#;
        let parsed: PersistedSession = serde_json::from_str(legacy_json)
            .expect("legacy session JSON without liked_tracks must deserialize");
        let normalized = normalize_persisted_session(parsed);
        assert!(normalized.liked_tracks.is_empty());
        assert_eq!(normalized.repeat_mode, "one");
        assert_eq!(normalized.theme, "light");
        assert_eq!(normalized.language, "en");

        let dup_session = normalize_persisted_session(PersistedSession {
            liked_tracks: vec![
                sample_track("vid1"),
                sample_track("  "),
                sample_track("vid2"),
                sample_track("vid1"),
            ],
            ..Default::default()
        });
        let ids: Vec<&str> = dup_session
            .liked_tracks
            .iter()
            .map(|t| t.video_id.as_str())
            .collect();
        assert_eq!(ids, vec!["vid1", "vid2"]);
    }
}
