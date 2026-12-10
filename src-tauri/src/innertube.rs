use crate::auth::{generate_sapisidhash, AuthSession, FIREFOX_LINUX_UA, YTM_ORIGIN};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;
use std::time::Duration;

const YTM_API_BASE: &str = "https://music.youtube.com/youtubei/v1";
const WEB_REMIX_CLIENT_NAME: &str = "WEB_REMIX";
const WEB_REMIX_CLIENT_VERSION: &str = "1.20250101.01.00";
const WEB_REMIX_CLIENT_ID: &str = "67";
const MAX_INNERTUBE_JSON_BYTES: usize = 5 * 1024 * 1024;
const MAX_LRCLIB_JSON_BYTES: usize = 1024 * 1024;

static SHARED_HTTP: OnceLock<reqwest::Client> = OnceLock::new();
static INNERTUBE_USE_PT: AtomicBool = AtomicBool::new(false);

/// Updates the active Innertube locale (`"pt"` / `"pt-br"` -> Portuguese/BR, everything else -> English/US).
pub fn set_innertube_language(language: &str) {
    let lower = language.trim().to_ascii_lowercase();
    let use_pt = matches!(lower.as_str(), "pt" | "pt-br" | "pt_br");
    INNERTUBE_USE_PT.store(use_pt, Ordering::SeqCst);
}

/// Returns the active Innertube locale code (`"pt"` or `"en"`).
pub fn current_innertube_language() -> &'static str {
    if INNERTUBE_USE_PT.load(Ordering::SeqCst) {
        "pt"
    } else {
        "en"
    }
}

/// Builds the YouTube Music `WEB_REMIX` Innertube context object for the given language code.
/// `"pt"` / `"pt-BR"` maps to `hl: "pt", gl: "BR"`; everything else defaults to `hl: "en", gl: "US"`.
pub fn base_context_for_lang(lang: &str) -> Value {
    let lower = lang.trim().to_ascii_lowercase();
    let (hl, gl) = if matches!(lower.as_str(), "pt" | "pt-br" | "pt_br") {
        ("pt", "BR")
    } else {
        ("en", "US")
    };
    json!({
        "client": {
            "clientName": WEB_REMIX_CLIENT_NAME,
            "clientVersion": WEB_REMIX_CLIENT_VERSION,
            "hl": hl,
            "gl": gl,
            "platform": "DESKTOP",
            "osName": "Linux",
            "osVersion": "x86_64"
        },
        "user": {
            "lockedSafetyMode": false
        }
    })
}

/// Returns a lazily initialized, shared HTTP client with connection pooling and HTTP/2 reuse.
pub fn get_shared_http_client() -> reqwest::Client {
    SHARED_HTTP
        .get_or_init(|| {
            reqwest::Client::builder()
                .timeout(Duration::from_secs(15))
                .pool_max_idle_per_host(8)
                .tcp_nodelay(true)
                .redirect(reqwest::redirect::Policy::none())
                .build()
                .expect("Falha ao inicializar pool HTTP compartilhado")
        })
        .clone()
}

/// Reads and parses a JSON response body while enforcing an upper byte limit to prevent
/// unbounded RAM allocation from oversized or malicious responses.
pub(crate) async fn read_json_bounded(
    mut resp: reqwest::Response,
    max_bytes: usize,
) -> Result<Value, String> {
    if let Some(content_len) = resp.content_length() {
        if content_len > max_bytes as u64 {
            return Err(format!(
                "Resposta JSON excedeu o limite seguro de {max_bytes} bytes ({content_len} bytes)"
            ));
        }
    }

    let initial_cap = resp
        .content_length()
        .map(|n| (n as usize).min(max_bytes))
        .unwrap_or(16 * 1024);
    let mut buf = Vec::with_capacity(initial_cap);

    while let Some(chunk) = resp
        .chunk()
        .await
        .map_err(|e| format!("Erro ao ler corpo JSON da resposta: {e}"))?
    {
        if buf.len().saturating_add(chunk.len()) > max_bytes {
            return Err(format!(
                "Resposta JSON excedeu o limite seguro de {max_bytes} bytes"
            ));
        }
        buf.extend_from_slice(&chunk);
    }

    serde_json::from_slice::<Value>(&buf).map_err(|e| format!("Falha ao decodificar JSON: {e}"))
}

/// Validates identifier tokens like videoId or playlistId to contain only safe alphanumeric and hyphen/underscore characters.
pub fn is_valid_identifier(id: &str, max_len: usize) -> bool {
    !id.is_empty()
        && id.len() <= max_len
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Clean, frontend-ready representation of a playable YouTube Music track.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct TrackItem {
    pub video_id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_text: String,
    pub duration_secs: f64,
    pub thumbnail_url: String,
}

/// Clean, frontend-ready representation of a YouTube Music playlist or album shelf item.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct PlaylistItem {
    pub playlist_id: String,
    pub title: String,
    pub subtitle: String,
    pub track_count_text: String,
    pub thumbnail_url: String,
}

/// A horizontal shelf / section on the YouTube Music Home screen.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct HomeSection {
    pub title: String,
    pub items: Vec<TrackItem>,
}

/// A single lyric line with an optional timestamp in seconds (from LRC synced lyrics).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimedLyricLine {
    pub time_secs: Option<f64>,
    pub text: String,
}

/// Clean, frontend-ready representation of track lyrics fetched from LRCLIB (synced LRC) or YouTube Music Innertube.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LyricsResponse {
    pub video_id: String,
    pub has_lyrics: bool,
    pub is_synced: bool,
    pub lines: Vec<String>,
    pub timed_lines: Vec<TimedLyricLine>,
    pub source_label: String,
}

/// Native Rust client for YouTube Music's internal Innertube (`WEB_REMIX`) API.
pub struct InnertubeClient {
    http: reqwest::Client,
}

impl InnertubeClient {
    pub fn new() -> Result<Self, String> {
        Ok(Self {
            http: get_shared_http_client(),
        })
    }

    fn base_context() -> Value {
        base_context_for_lang(current_innertube_language())
    }

    pub async fn post_endpoint(
        &self,
        endpoint: &str,
        mut payload: Value,
        auth: Option<&AuthSession>,
    ) -> Result<Value, String> {
        if let Some(obj) = payload.as_object_mut() {
            obj.insert("context".to_string(), Self::base_context());
        }

        let url = format!("{YTM_API_BASE}/{endpoint}?prettyPrint=false");
        let mut req = self
            .http
            .post(&url)
            .header("User-Agent", FIREFOX_LINUX_UA)
            .header("Content-Type", "application/json")
            .header("Origin", YTM_ORIGIN)
            .header("Referer", "https://music.youtube.com/")
            .header("X-Origin", YTM_ORIGIN)
            .header("X-YouTube-Client-Name", WEB_REMIX_CLIENT_ID)
            .header("X-YouTube-Client-Version", WEB_REMIX_CLIENT_VERSION)
            .header("X-Goog-Visitor-Id", "");

        if let Some(session) = auth {
            if session.is_authenticated && !session.sapisid.is_empty() {
                let sapisidhash = generate_sapisidhash(&session.sapisid, YTM_ORIGIN);
                req = req
                    .header("Cookie", &session.cookie_header)
                    .header("Authorization", sapisidhash)
                    .header("X-Goog-AuthUser", "0");
            }
        }

        let resp = req
            .json(&payload)
            .send()
            .await
            .map_err(|e| format!("Erro de rede na chamada Innertube ({endpoint}): {e}"))?;

        if !resp.status().is_success() {
            return Err(format!(
                "Innertube ({endpoint}) retornou HTTP {}",
                resp.status()
            ));
        }

        read_json_bounded(resp, MAX_INNERTUBE_JSON_BYTES)
            .await
            .map_err(|e| format!("Falha ao decodificar JSON do Innertube ({endpoint}): {e}"))
    }
}

/// Fetches the YouTube Music Home feed (`FEmusic_home`), returning sections of playable tracks.
/// Returns an empty list if unauthenticated, offline, or if Innertube returns empty shelves.
pub async fn fetch_home(auth: Option<&AuthSession>) -> Result<Vec<HomeSection>, String> {
    let client = InnertubeClient::new()?;
    let payload = json!({
        "browseId": "FEmusic_home"
    });

    if let Ok(data) = client.post_endpoint("browse", payload, auth).await {
        let sections = extract_home_sections(&data);
        if !sections.is_empty() {
            return Ok(sections);
        }
    }

    Ok(Vec::new())
}

/// Maps a user-facing search filter key to the official YouTube Music `WEB_REMIX` `params` token.
pub fn resolve_search_filter_params(filter: Option<&str>) -> Option<&'static str> {
    let f = filter?.trim().to_lowercase();
    match f.as_str() {
        "" | "all" | "tudo" => None,
        "songs" | "musicas" | "músicas" => Some("EgWKAQIIAWoKEAkQBRAKEAMQBA%3D%3D"),
        "videos" | "vídeos" => Some("EgWKAQIQAWoKEAkQChAFEAMQBA%3D%3D"),
        "albums" | "albuns" | "álbuns" => Some("EgWKAQIYAWoKEAkQChAFEAMQBA%3D%3D"),
        "artists" | "artistas" => Some("EgWKAQIgAWoKEAkQChAFEAMQBA%3D%3D"),
        "playlists" => Some("EgeKAQQoADgBagwQDhAKEAMQBRAJEAQ%3D"),
        _ => None,
    }
}

/// Searches YouTube Music (`youtubei/v1/search`) for songs and videos matching `query`.
pub async fn search_music(
    query: &str,
    auth: Option<&AuthSession>,
) -> Result<Vec<TrackItem>, String> {
    search_music_filtered(query, None, auth).await
}

/// Searches YouTube Music (`youtubei/v1/search`) with optional `WEB_REMIX` category filter `params`.
/// Automatically falls back to an unfiltered search if the filtered query returns empty results.
pub async fn search_music_filtered(
    query: &str,
    filter: Option<&str>,
    auth: Option<&AuthSession>,
) -> Result<Vec<TrackItem>, String> {
    let trimmed: String = query.trim().chars().take(200).collect();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }

    let client = InnertubeClient::new()?;

    // 1. If a specific filter parameter is requested, try filtered search first
    if let Some(params) = resolve_search_filter_params(filter) {
        let filtered_payload = json!({
            "query": trimmed.as_str(),
            "params": params
        });

        if let Ok(data) = client.post_endpoint("search", filtered_payload, auth).await {
            let mut tracks = Vec::new();
            collect_tracks_recursive(&data, &mut tracks);
            deduplicate_tracks(&mut tracks);
            if !tracks.is_empty() {
                return Ok(tracks);
            }
        }
    }

    // 2. Unfiltered search (or automatic fallback if filtered search returned empty)
    let payload = json!({
        "query": trimmed.as_str()
    });

    if let Ok(data) = client.post_endpoint("search", payload, auth).await {
        let mut tracks = Vec::new();
        collect_tracks_recursive(&data, &mut tracks);
        deduplicate_tracks(&mut tracks);
        if !tracks.is_empty() {
            return Ok(tracks);
        }
    }

    Ok(Vec::new())
}

/// Fetches the user's "Liked Music" playlist (`browseId: "VLLM"`).
pub async fn fetch_liked_music(auth: Option<&AuthSession>) -> Result<Vec<TrackItem>, String> {
    let client = InnertubeClient::new()?;
    let payload = json!({
        "browseId": "VLLM"
    });

    if let Ok(data) = client.post_endpoint("browse", payload, auth).await {
        let mut tracks = Vec::new();
        collect_tracks_recursive(&data, &mut tracks);
        deduplicate_tracks(&mut tracks);
        if !tracks.is_empty() {
            return Ok(tracks);
        }
    }

    Ok(Vec::new())
}

/// Sends a Like (`like/like`) or Remove Like (`like/removelike`) mutation to YouTube Music Innertube.
pub async fn set_track_like_status(
    video_id: &str,
    liked: bool,
    auth: &AuthSession,
) -> Result<(), String> {
    if !auth.is_authenticated || auth.sapisid.is_empty() {
        return Err("Usuário não autenticado para sincronizar curtidas.".to_string());
    }
    let trimmed_id = video_id.trim();
    if !is_valid_identifier(trimmed_id, 32) {
        return Err("Identificador de faixa inválido.".to_string());
    }

    let endpoint = if liked {
        "like/like"
    } else {
        "like/removelike"
    };
    let client = InnertubeClient::new()?;
    let payload = json!({
        "target": {
            "videoId": trimmed_id
        }
    });
    client.post_endpoint(endpoint, payload, Some(auth)).await?;
    Ok(())
}

/// Fetches the user's saved playlists from their library (`browseId: "FEmusic_liked_playlists"`).
pub async fn fetch_user_playlists(auth: Option<&AuthSession>) -> Result<Vec<PlaylistItem>, String> {
    let client = InnertubeClient::new()?;
    let payload = json!({
        "browseId": "FEmusic_liked_playlists"
    });

    if let Ok(data) = client.post_endpoint("browse", payload, auth).await {
        let mut playlists = Vec::new();
        collect_playlists_recursive(&data, &mut playlists);
        deduplicate_playlists(&mut playlists);
        if !playlists.is_empty() {
            return Ok(playlists);
        }
    }

    Ok(Vec::new())
}

/// Creates a new private YouTube Music playlist for an authenticated user (`playlist/create`).
pub async fn create_ytm_playlist(
    title: &str,
    description: &str,
    auth: &AuthSession,
) -> Result<PlaylistItem, String> {
    if !auth.is_authenticated || auth.sapisid.is_empty() {
        return Err("Usuário não autenticado para criar playlists.".to_string());
    }

    let clean_title: String = title.trim().chars().take(150).collect();
    if clean_title.is_empty() {
        return Err("O título da playlist não pode estar vazio.".to_string());
    }
    let clean_desc: String = description.trim().chars().take(500).collect();

    let client = InnertubeClient::new()?;
    let payload = json!({
        "title": clean_title,
        "description": clean_desc,
        "privacyStatus": "PRIVATE"
    });

    let data = client
        .post_endpoint("playlist/create", payload, Some(auth))
        .await?;

    let raw_playlist_id = data
        .get("playlistId")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .or_else(|| find_first_string_key(&data, "playlistId"))
        .filter(|id| !id.is_empty())
        .ok_or_else(|| {
            "Resposta do YouTube Music não retornou o ID da playlist criada.".to_string()
        })?;

    let normalized_id = if raw_playlist_id.starts_with("VL") {
        raw_playlist_id
    } else {
        format!("VL{raw_playlist_id}")
    };

    let subtitle = if clean_desc.is_empty() {
        "Playlist privada • YouTube Music".to_string()
    } else {
        clean_desc
    };

    Ok(PlaylistItem {
        playlist_id: normalized_id,
        title: clean_title,
        subtitle,
        track_count_text: "0 faixas".to_string(),
        thumbnail_url: String::new(),
    })
}

/// Normalizes a YouTube Music playlist ID for write endpoints (`browse/edit_playlist`),
/// stripping the leading `"VL"` browse prefix and validating the underlying ID.
fn normalize_edit_playlist_id(playlist_id: &str) -> Result<String, String> {
    let trimmed = playlist_id.trim();
    let raw = trimmed.strip_prefix("VL").unwrap_or(trimmed);
    if !is_valid_identifier(raw, 64) {
        return Err("Identificador de playlist inválido.".to_string());
    }
    Ok(raw.to_string())
}

/// Adds a track (`video_id`) to an existing YouTube Music playlist (`browse/edit_playlist`).
pub async fn add_track_to_ytm_playlist(
    playlist_id: &str,
    video_id: &str,
    auth: &AuthSession,
) -> Result<(), String> {
    if !auth.is_authenticated || auth.sapisid.is_empty() {
        return Err("Usuário não autenticado para editar playlists.".to_string());
    }

    let raw_pl_id = normalize_edit_playlist_id(playlist_id)?;
    let trimmed_vid = video_id.trim();
    if !is_valid_identifier(trimmed_vid, 32) {
        return Err("Identificador de faixa inválido.".to_string());
    }

    let client = InnertubeClient::new()?;
    let payload = json!({
        "playlistId": raw_pl_id,
        "actions": [
            {
                "action": "ACTION_ADD_VIDEO",
                "addedVideoId": trimmed_vid
            }
        ]
    });

    let data = client
        .post_endpoint("browse/edit_playlist", payload, Some(auth))
        .await?;

    if let Some(status) = data.get("status").and_then(|v| v.as_str()) {
        if status != "STATUS_SUCCEEDED" {
            return Err(format!(
                "YouTube Music recusou a edição da playlist ({status})."
            ));
        }
    }

    Ok(())
}

/// Fetches tracks inside a specific playlist (`browseId` prefixed with `VL` if needed).
pub async fn fetch_playlist_tracks(
    playlist_id: &str,
    auth: Option<&AuthSession>,
) -> Result<Vec<TrackItem>, String> {
    let trimmed = playlist_id.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }

    let bare_id = trimmed
        .strip_prefix("VL")
        .or_else(|| trimmed.strip_prefix("FE"))
        .unwrap_or(trimmed);
    if !is_valid_identifier(bare_id, 64) {
        return Ok(Vec::new());
    }

    let browse_id = if trimmed.starts_with("VL") || trimmed.starts_with("FE") {
        trimmed.to_string()
    } else {
        format!("VL{trimmed}")
    };

    let client = InnertubeClient::new()?;
    let payload = json!({
        "browseId": browse_id
    });

    if let Ok(data) = client.post_endpoint("browse", payload, auth).await {
        let mut tracks = Vec::new();
        collect_tracks_recursive(&data, &mut tracks);
        deduplicate_tracks(&mut tracks);
        if !tracks.is_empty() {
            return Ok(tracks);
        }
    }

    Ok(Vec::new())
}

/// Builds the 3 ordered `/youtubei/v1/next` payloads for YouTube Music Song Radio / Smart Automix.
fn build_radio_next_payloads(video_id: &str) -> [Value; 3] {
    [
        json!({
            "videoId": video_id,
            "playlistId": format!("RDAMVM{video_id}"),
            "params": "wAEB",
            "isAudioOnly": true,
            "enablePersistentPlaylistPanel": true
        }),
        json!({
            "videoId": video_id,
            "playlistId": format!("RDAMVM{video_id}"),
            "isAudioOnly": true,
            "enablePersistentPlaylistPanel": true
        }),
        json!({
            "videoId": video_id,
            "playlistId": format!("RD{video_id}"),
            "isAudioOnly": true,
            "enablePersistentPlaylistPanel": true
        }),
    ]
}

fn extract_tracks_excluding(data: &Value, excluded_video_id: &str) -> Vec<TrackItem> {
    let mut tracks = Vec::new();
    collect_tracks_recursive(data, &mut tracks);
    deduplicate_tracks(&mut tracks);
    tracks.retain(|t| t.video_id != excluded_video_id);
    tracks
}

/// Recursively locates the YouTube Music "Related" tab browse ID (`MPTRt...`) inside a `/next` payload.
fn extract_related_browse_id(node: &Value) -> Option<String> {
    match node {
        Value::Object(map) => {
            if let Some(tab) = map.get("tabRenderer") {
                let tab_title = tab
                    .get("title")
                    .and_then(|v| v.as_str())
                    .or_else(|| tab.pointer("/title/runs/0/text").and_then(|v| v.as_str()))
                    .or_else(|| tab.pointer("/title/simpleText").and_then(|v| v.as_str()))
                    .unwrap_or("");

                let lower_title = tab_title.to_lowercase();
                if let Some(bid) = tab
                    .pointer("/endpoint/browseEndpoint/browseId")
                    .and_then(|v| v.as_str())
                {
                    let trimmed = bid.trim();
                    if !trimmed.is_empty()
                        && (trimmed.starts_with("MPTRt")
                            || lower_title.contains("related")
                            || lower_title.contains("relacionad"))
                    {
                        return Some(trimmed.to_string());
                    }
                }
            }

            if let Some(browse_ep) = map.get("browseEndpoint") {
                if let Some(bid) = browse_ep.get("browseId").and_then(|v| v.as_str()) {
                    let trimmed = bid.trim();
                    if trimmed.starts_with("MPTRt") {
                        return Some(trimmed.to_string());
                    }
                }
            }

            for val in map.values() {
                if let Some(found) = extract_related_browse_id(val) {
                    return Some(found);
                }
            }
            None
        }
        Value::Array(arr) => {
            for item in arr {
                if let Some(found) = extract_related_browse_id(item) {
                    return Some(found);
                }
            }
            None
        }
        _ => None,
    }
}

/// Fetches continuous Song Radio / Smart Automix recommendations (`/youtubei/v1/next` with `RDAMVM`)
/// based on `video_id`. Returns an empty list if YouTube Music yields no tracks or on network error.
pub async fn fetch_radio_up_next(
    video_id: &str,
    auth: Option<&AuthSession>,
) -> Result<Vec<TrackItem>, String> {
    let trimmed_id = video_id.trim();
    if !is_valid_identifier(trimmed_id, 32) {
        return Ok(Vec::new());
    }

    let client = InnertubeClient::new()?;
    for payload in build_radio_next_payloads(trimmed_id) {
        if let Ok(data) = client.post_endpoint("next", payload, auth).await {
            let tracks = extract_tracks_excluding(&data, trimmed_id);
            if !tracks.is_empty() {
                return Ok(tracks);
            }
        }
    }

    Ok(Vec::new())
}

/// Fetches genuine related/similar tracks for `video_id` by inspecting the `/youtubei/v1/next`
/// `RDAMVM` response for YouTube Music's official Related tab (`MPTRt...`), querying
/// `/youtubei/v1/browse` when present, and combining/falling back to the `RDAMVM` radio tracks.
pub async fn fetch_related_tracks(
    video_id: &str,
    auth: Option<&AuthSession>,
) -> Result<Vec<TrackItem>, String> {
    let trimmed_id = video_id.trim();
    if !is_valid_identifier(trimmed_id, 32) {
        return Ok(Vec::new());
    }

    let client = InnertubeClient::new()?;
    let mut related_browse_id: Option<String> = None;
    let mut radio_tracks: Vec<TrackItem> = Vec::new();

    for payload in build_radio_next_payloads(trimmed_id) {
        if let Ok(data) = client.post_endpoint("next", payload, auth).await {
            if related_browse_id.is_none() {
                related_browse_id = extract_related_browse_id(&data);
            }
            if radio_tracks.is_empty() {
                radio_tracks = extract_tracks_excluding(&data, trimmed_id);
            }
            if !radio_tracks.is_empty() {
                break;
            }
        }
    }

    if let Some(browse_id) = related_browse_id {
        let browse_payload = json!({
            "browseId": browse_id
        });
        if let Ok(browse_data) = client.post_endpoint("browse", browse_payload, auth).await {
            let mut combined = Vec::new();
            collect_tracks_recursive(&browse_data, &mut combined);
            combined.extend(radio_tracks);
            deduplicate_tracks(&mut combined);
            combined.retain(|t| t.video_id != trimmed_id);
            return Ok(combined);
        }
    }

    Ok(radio_tracks)
}

/// Fetches track lyrics, prioritizing timestamp-synchronized LRC lyrics from LRCLIB
/// and falling back to YouTube Music Innertube (`/youtubei/v1/next` -> `MPLYt...` -> `/youtubei/v1/browse`)
/// or plain LRCLIB lyrics when synced lyrics are unavailable.
pub async fn fetch_track_lyrics(
    video_id: &str,
    title: Option<&str>,
    artist: Option<&str>,
    auth: Option<&AuthSession>,
) -> Result<LyricsResponse, String> {
    let trimmed_id = video_id.trim();
    if !trimmed_id.is_empty() && !is_valid_identifier(trimmed_id, 32) {
        return Ok(LyricsResponse {
            video_id: trimmed_id.to_string(),
            has_lyrics: false,
            is_synced: false,
            lines: Vec::new(),
            timed_lines: Vec::new(),
            source_label: "Identificador de faixa inválido".to_string(),
        });
    }

    let client = InnertubeClient::new()?;
    let clean_title = title.map(|s| s.trim()).unwrap_or("");
    let clean_artist = artist.map(|s| s.trim()).unwrap_or("");

    // 1. Prioritize LRCLIB for timestamp-synchronized LRC lyrics
    let mut plain_lrclib_fallback: Option<Vec<TimedLyricLine>> = None;
    if !clean_title.is_empty() {
        if let Some((timed_lines, is_synced)) =
            fetch_lrclib_lyrics(&client.http, clean_title, clean_artist).await
        {
            if is_synced && !timed_lines.is_empty() {
                let lines = timed_lines.iter().map(|l| l.text.clone()).collect();
                return Ok(LyricsResponse {
                    video_id: trimmed_id.to_string(),
                    has_lyrics: true,
                    is_synced: true,
                    lines,
                    timed_lines,
                    source_label: "Sincronizada (LRCLIB)".to_string(),
                });
            } else if !timed_lines.is_empty() {
                plain_lrclib_fallback = Some(timed_lines);
            }
        }
    }

    // 2. Try YouTube Music Innertube `/youtubei/v1/next` -> `MPLYt...` -> `/youtubei/v1/browse`
    if !trimmed_id.is_empty() {
        let next_payload = json!({
            "videoId": trimmed_id
        });

        if let Ok(next_data) = client.post_endpoint("next", next_payload, auth).await {
            if let Some(lyrics_browse_id) = find_lyrics_browse_id_recursive(&next_data) {
                let browse_payload = json!({
                    "browseId": lyrics_browse_id
                });

                if let Ok(browse_data) = client.post_endpoint("browse", browse_payload, auth).await
                {
                    let lines = extract_innertube_lyrics_lines(&browse_data);
                    if !lines.is_empty() {
                        let timed_lines = lines
                            .iter()
                            .map(|text| TimedLyricLine {
                                time_secs: None,
                                text: text.clone(),
                            })
                            .collect();
                        return Ok(LyricsResponse {
                            video_id: trimmed_id.to_string(),
                            has_lyrics: true,
                            is_synced: false,
                            lines,
                            timed_lines,
                            source_label: "YouTube Music (estimada)".to_string(),
                        });
                    }
                }
            }
        }
    }

    // 3. Fall back to plain LRCLIB lyrics if found
    if let Some(timed_lines) = plain_lrclib_fallback {
        let lines = timed_lines.iter().map(|l| l.text.clone()).collect();
        return Ok(LyricsResponse {
            video_id: trimmed_id.to_string(),
            has_lyrics: true,
            is_synced: false,
            lines,
            timed_lines,
            source_label: "LRCLIB (estimada)".to_string(),
        });
    }

    Ok(LyricsResponse {
        video_id: trimmed_id.to_string(),
        has_lyrics: false,
        is_synced: false,
        lines: Vec::new(),
        timed_lines: Vec::new(),
        source_label: "Letra indisponível para esta faixa".to_string(),
    })
}

fn find_lyrics_browse_id_recursive(node: &Value) -> Option<String> {
    match node {
        Value::Object(map) => {
            if let Some(tab) = map.get("tabRenderer") {
                let tab_title = tab
                    .get("title")
                    .and_then(|v| v.as_str())
                    .or_else(|| tab.pointer("/title/runs/0/text").and_then(|v| v.as_str()))
                    .unwrap_or("");

                let lower_title = tab_title.to_lowercase();
                if lower_title.contains("lyrics") || lower_title.contains("letra") {
                    if let Some(bid) = tab
                        .pointer("/endpoint/browseEndpoint/browseId")
                        .and_then(|v| v.as_str())
                    {
                        if !bid.trim().is_empty() {
                            return Some(bid.trim().to_string());
                        }
                    }
                }
            }

            if let Some(browse_ep) = map.get("browseEndpoint") {
                if let Some(bid) = browse_ep.get("browseId").and_then(|v| v.as_str()) {
                    if bid.trim().starts_with("MPLYt") {
                        return Some(bid.trim().to_string());
                    }
                }
            }

            for val in map.values() {
                if let Some(found) = find_lyrics_browse_id_recursive(val) {
                    return Some(found);
                }
            }
            None
        }
        Value::Array(arr) => {
            for item in arr {
                if let Some(found) = find_lyrics_browse_id_recursive(item) {
                    return Some(found);
                }
            }
            None
        }
        _ => None,
    }
}

fn extract_innertube_lyrics_lines(node: &Value) -> Vec<String> {
    let mut raw_chunks = Vec::new();
    collect_lyrics_description_recursive(node, &mut raw_chunks);

    if raw_chunks.is_empty() {
        return Vec::new();
    }

    let combined = raw_chunks.join("\n");
    combined
        .lines()
        .map(|l| l.trim().to_string())
        .collect::<Vec<String>>()
}

fn collect_lyrics_description_recursive(node: &Value, out: &mut Vec<String>) {
    match node {
        Value::Object(map) => {
            if let Some(shelf) = map.get("musicDescriptionShelfRenderer") {
                if let Some(runs) = shelf
                    .pointer("/description/runs")
                    .and_then(|v| v.as_array())
                {
                    let text: String = runs
                        .iter()
                        .filter_map(|r| r.get("text").and_then(|t| t.as_str()))
                        .collect();
                    if !text.trim().is_empty() {
                        out.push(text);
                    }
                }
                return;
            }
            for val in map.values() {
                collect_lyrics_description_recursive(val, out);
            }
        }
        Value::Array(arr) => {
            for item in arr {
                collect_lyrics_description_recursive(item, out);
            }
        }
        _ => {}
    }
}

fn sanitize_track_title_for_lyrics(title: &str) -> String {
    let mut cleaned = title.trim().to_string();
    for marker in [
        "(Official Video)",
        "(Official Music Video)",
        "(Official Audio)",
        "(Official Lyric Video)",
        "(Lyric Video)",
        "(Lyrics)",
        "(Audio)",
        "[Official Video]",
        "[Official Music Video]",
        "[Official Audio]",
        "[Lyrics]",
        "[Audio]",
        "[HD]",
        "[4K]",
    ] {
        if let Some(idx) = cleaned
            .to_ascii_lowercase()
            .find(&marker.to_ascii_lowercase())
        {
            cleaned.replace_range(idx..idx + marker.len(), "");
        }
    }
    cleaned.split_whitespace().collect::<Vec<_>>().join(" ")
}

async fn fetch_lrclib_lyrics(
    http: &reqwest::Client,
    title: &str,
    artist: &str,
) -> Option<(Vec<TimedLyricLine>, bool)> {
    let cleaned_title = sanitize_track_title_for_lyrics(title);
    let clean_artist = artist.split([',', '&']).next().unwrap_or(artist).trim();
    let has_valid_artist = !clean_artist.is_empty()
        && !clean_artist.eq_ignore_ascii_case("YouTube Music")
        && !clean_artist.eq_ignore_ascii_case("YouTube Music Radio");

    let mut plain_candidate: Option<Vec<TimedLyricLine>> = None;

    // 1. Try direct `/api/get` when both artist and title are known
    if has_valid_artist {
        for candidate_title in [title, cleaned_title.as_str()] {
            if candidate_title.is_empty() {
                continue;
            }
            if let Ok(resp) = http
                .get("https://lrclib.net/api/get")
                .header("User-Agent", FIREFOX_LINUX_UA)
                .query(&[
                    ("artist_name", clean_artist),
                    ("track_name", candidate_title),
                ])
                .send()
                .await
            {
                if resp.status().is_success() {
                    if let Ok(json_val) = read_json_bounded(resp, MAX_LRCLIB_JSON_BYTES).await {
                        if let Some((lines, is_synced)) = parse_lrclib_record(&json_val) {
                            if is_synced {
                                return Some((lines, true));
                            }
                            if plain_candidate.is_none() {
                                plain_candidate = Some(lines);
                            }
                        }
                    }
                }
            }
            if candidate_title == cleaned_title {
                break;
            }
        }
    }

    // 2. Fallback to `/api/search?q=...`, scanning all hits for a synced LRC entry first
    let search_q = if has_valid_artist {
        format!("{clean_artist} {cleaned_title}")
    } else {
        cleaned_title.clone()
    };

    if let Ok(resp) = http
        .get("https://lrclib.net/api/search")
        .header("User-Agent", FIREFOX_LINUX_UA)
        .query(&[("q", search_q.as_str())])
        .send()
        .await
    {
        if resp.status().is_success() {
            if let Ok(Value::Array(items)) = read_json_bounded(resp, MAX_LRCLIB_JSON_BYTES).await {
                for item in &items {
                    if let Some((lines, is_synced)) = parse_lrclib_record(item) {
                        if is_synced {
                            return Some((lines, true));
                        }
                        if plain_candidate.is_none() {
                            plain_candidate = Some(lines);
                        }
                    }
                }
            }
        }
    }

    plain_candidate.map(|lines| (lines, false))
}

fn parse_lrclib_record(record: &Value) -> Option<(Vec<TimedLyricLine>, bool)> {
    if let Some(synced) = record.get("syncedLyrics").and_then(|v| v.as_str()) {
        let timed = parse_lrc_lyrics(synced);
        if !timed.is_empty() {
            return Some((timed, true));
        }
    }

    if let Some(plain) = record.get("plainLyrics").and_then(|v| v.as_str()) {
        let lines: Vec<TimedLyricLine> = plain
            .lines()
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty())
            .map(|text| TimedLyricLine {
                time_secs: None,
                text,
            })
            .collect();
        if !lines.is_empty() {
            return Some((lines, false));
        }
    }

    None
}

fn parse_lrc_timestamp_tag(tag: &str) -> Option<f64> {
    let parts: Vec<&str> = tag.split(':').collect();
    match parts.len() {
        2 => {
            let mins: f64 = parts[0].trim().parse().ok()?;
            let secs: f64 = parts[1].trim().replace(',', ".").parse().ok()?;
            if mins >= 0.0 && secs >= 0.0 {
                Some(mins * 60.0 + secs)
            } else {
                None
            }
        }
        3 => {
            // Supports either hh:mm:ss or mm:ss:cc
            let p0: f64 = parts[0].trim().parse().ok()?;
            let p1: f64 = parts[1].trim().parse().ok()?;
            let p2: f64 = parts[2].trim().replace(',', ".").parse().ok()?;
            if parts[2].contains('.') || parts[2].contains(',') {
                Some(p0 * 3600.0 + p1 * 60.0 + p2)
            } else {
                Some(p0 * 60.0 + p1 + p2 / 100.0)
            }
        }
        _ => None,
    }
}

pub fn parse_lrc_lyrics(synced: &str) -> Vec<TimedLyricLine> {
    let mut offset_secs: f64 = 0.0;
    let mut timed_lines: Vec<TimedLyricLine> = Vec::new();

    for raw_line in synced.lines() {
        let mut rest = raw_line.trim();
        if rest.is_empty() {
            continue;
        }

        // Check for [offset:ms] tag
        if rest.starts_with("[offset:") && rest.ends_with(']') {
            if let Ok(ms) = rest[8..rest.len() - 1].trim().parse::<f64>() {
                offset_secs = ms / 1000.0;
            }
            continue;
        }

        let mut timestamps: Vec<f64> = Vec::new();
        while rest.starts_with('[') {
            let Some(close_idx) = rest.find(']') else {
                break;
            };
            let inside = rest[1..close_idx].trim();
            if let Some(ts) = parse_lrc_timestamp_tag(inside) {
                timestamps.push((ts - offset_secs).max(0.0));
                rest = rest[close_idx + 1..].trim_start();
            } else if inside.contains(':') {
                // Metadata tag like [ar:...], [ti:...], [al:...]
                rest = "";
                break;
            } else {
                break;
            }
        }

        if timestamps.is_empty() {
            continue;
        }

        let text = rest.trim();
        let display_text = if text.is_empty() {
            "♪".to_string()
        } else {
            text.to_string()
        };

        for ts in timestamps {
            timed_lines.push(TimedLyricLine {
                time_secs: Some(ts),
                text: display_text.clone(),
            });
        }
    }

    timed_lines.sort_by(|a, b| {
        a.time_secs
            .unwrap_or(0.0)
            .partial_cmp(&b.time_secs.unwrap_or(0.0))
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    while timed_lines.last().is_some_and(|l| l.text == "♪") {
        timed_lines.pop();
    }

    timed_lines
}

#[cfg(test)]
mod lyrics_tests {
    use super::*;

    #[test]
    fn test_parse_lrc_lyrics_with_timestamps_and_multi_tags() {
        let sample = "[ar:Kavinsky]
[ti:Nightcall]
[00:10.50] I'm giving you a night call
[00:15.20][01:20.00] To tell you how I feel
[00:22.00]
[01:25.00]
";
        let parsed = parse_lrc_lyrics(sample);
        assert_eq!(parsed.len(), 4);
        assert_eq!(parsed[0].text, "I'm giving you a night call");
        assert!((parsed[0].time_secs.unwrap() - 10.5).abs() < 0.01);
        assert_eq!(parsed[1].text, "To tell you how I feel");
        assert!((parsed[1].time_secs.unwrap() - 15.2).abs() < 0.01);
        assert_eq!(parsed[2].text, "♪");
        assert!((parsed[2].time_secs.unwrap() - 22.0).abs() < 0.01);
        assert_eq!(parsed[3].text, "To tell you how I feel");
        assert!((parsed[3].time_secs.unwrap() - 80.0).abs() < 0.01);
    }
}

// ============================================================================
// Recursive Innertube JSON Walkers & Parsers
// ============================================================================

fn extract_home_sections(root: &Value) -> Vec<HomeSection> {
    let mut sections = Vec::new();
    collect_sections_recursive(root, &mut sections);

    if sections.is_empty() {
        let mut flat_tracks = Vec::new();
        collect_tracks_recursive(root, &mut flat_tracks);
        deduplicate_tracks(&mut flat_tracks);
        if !flat_tracks.is_empty() {
            sections.push(HomeSection {
                title: "Destaques do YouTube Music".to_string(),
                items: flat_tracks,
            });
        }
    }

    sections
}

fn collect_sections_recursive(node: &Value, out: &mut Vec<HomeSection>) {
    match node {
        Value::Object(map) => {
            for shelf_key in ["musicCarouselShelfRenderer", "musicShelfRenderer"] {
                if let Some(shelf) = map.get(shelf_key) {
                    let title =
                        extract_shelf_title(shelf).unwrap_or_else(|| "Recomendações".to_string());
                    let mut tracks = Vec::new();
                    if let Some(contents) = shelf.get("contents") {
                        collect_tracks_recursive(contents, &mut tracks);
                    }
                    deduplicate_tracks(&mut tracks);
                    if !tracks.is_empty() {
                        out.push(HomeSection {
                            title,
                            items: tracks,
                        });
                    }
                    return;
                }
            }

            for val in map.values() {
                collect_sections_recursive(val, out);
            }
        }
        Value::Array(arr) => {
            for item in arr {
                collect_sections_recursive(item, out);
            }
        }
        _ => {}
    }
}

fn extract_shelf_title(shelf: &Value) -> Option<String> {
    let candidates = [
        "/header/musicCarouselShelfBasicHeaderRenderer/title/runs/0/text",
        "/title/runs/0/text",
        "/header/musicCardShelfHeaderBasicRenderer/title/runs/0/text",
    ];
    for ptr in candidates {
        if let Some(text) = shelf.pointer(ptr).and_then(|v| v.as_str()) {
            let trimmed = text.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RunNavKind {
    Artist,
    Album,
    Other,
}

fn extract_browse_page_type(node: &Value) -> Option<&str> {
    node.pointer(
        "/navigationEndpoint/browseEndpoint/browseEndpointContextSupportedConfigs/browseEndpointContextMusicConfig/pageType",
    )
    .and_then(|v| v.as_str())
}

fn is_non_track_page_type(page_type: &str) -> bool {
    matches!(
        page_type,
        "MUSIC_PAGE_TYPE_ARTIST"
            | "MUSIC_PAGE_TYPE_ALBUM"
            | "MUSIC_PAGE_TYPE_PLAYLIST"
            | "MUSIC_PAGE_TYPE_USER_CHANNEL"
            | "MUSIC_PAGE_TYPE_PODCAST_SHOW_DETAIL_PAGE"
    )
}

fn classify_run_nav(run: &Value) -> RunNavKind {
    if let Some(page_type) = extract_browse_page_type(run) {
        match page_type {
            "MUSIC_PAGE_TYPE_ARTIST" | "MUSIC_PAGE_TYPE_USER_CHANNEL" => {
                return RunNavKind::Artist;
            }
            "MUSIC_PAGE_TYPE_ALBUM" => {
                return RunNavKind::Album;
            }
            _ => {}
        }
    }

    if let Some(browse_id) = run
        .pointer("/navigationEndpoint/browseEndpoint/browseId")
        .and_then(|v| v.as_str())
    {
        if browse_id.starts_with("UC") {
            return RunNavKind::Artist;
        }
        if browse_id.starts_with("MPREb") {
            return RunNavKind::Album;
        }
    }

    RunNavKind::Other
}

fn is_abbreviated_count(lower: &str) -> bool {
    const SUFFIXES: [&str; 12] = [
        "mil+", "mi+", "bi+", "mil", "mi", "bi", "k+", "m+", "b+", "k", "m", "b",
    ];
    for suffix in SUFFIXES {
        if let Some(prefix) = lower.strip_suffix(suffix) {
            let p = prefix.trim();
            if !p.is_empty()
                && p.chars().any(|c| c.is_ascii_digit())
                && p.chars()
                    .all(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | ' '))
            {
                return true;
            }
        }
    }
    false
}

/// Returns `true` when `token` is non-artist/non-album metadata (separator, duration, type badge,
/// release year, or EN/PT play/view/listener/subscriber count) so it is never assigned to `artist` or `album`.
pub fn is_non_artist_metadata_token(token: &str) -> bool {
    let trimmed = token.trim();
    if trimmed.is_empty() {
        return true;
    }

    if trimmed.chars().all(|c| {
        c.is_whitespace() || matches!(c, '•' | '·' | '-' | '–' | '—' | '&' | ',' | '|' | '/')
    }) {
        return true;
    }

    if looks_like_duration(trimmed) {
        return true;
    }

    let lower = trimmed.to_lowercase();

    if matches!(
        lower.as_str(),
        "song"
            | "songs"
            | "video"
            | "videos"
            | "música"
            | "músicas"
            | "musica"
            | "musicas"
            | "vídeo"
            | "vídeos"
            | "artist"
            | "artista"
            | "album"
            | "álbum"
            | "single"
            | "ep"
            | "playlist"
            | "podcast"
            | "episode"
            | "episódio"
            | "episodio"
            | "station"
            | "estação"
            | "estacao"
            | "radio"
            | "rádio"
            | "explicit"
            | "explícito"
            | "explicito"
            | "live"
            | "ao vivo"
            | "profile"
            | "perfil"
            | "audiobook"
            | "community playlist"
            | "playlist da comunidade"
            | "youtube music"
            | "youtube music radio"
            | "unknown artist"
            | "artista desconhecido"
            | "rádio automática"
            | "autoplay radio"
    ) {
        return true;
    }

    // Standalone 4-digit release years (1900..=2100)
    if trimmed.len() == 4 && trimmed.chars().all(|c| c.is_ascii_digit()) {
        if let Ok(year) = trimmed.parse::<u16>() {
            if (1900..=2100).contains(&year) {
                return true;
            }
        }
    }

    // Standalone abbreviated counts (e.g., "125M", "1,2 mi", "450 mil", "10K+")
    if is_abbreviated_count(&lower) {
        return true;
    }

    // Digit-bearing EN & PT play/view/listener/subscriber/count phrases
    if lower.chars().any(|c| c.is_ascii_digit()) {
        for word in lower.split(|c: char| !c.is_alphanumeric()) {
            if word.is_empty() {
                continue;
            }
            let is_count_keyword = word.starts_with("reproduç")
                || word.starts_with("reproduc")
                || word.starts_with("reproduz")
                || word.starts_with("tocad")
                || word.starts_with("visualizaç")
                || word.starts_with("visualizac")
                || word.starts_with("ouvinte")
                || word.starts_with("inscrit")
                || word.starts_with("seguidor")
                || matches!(
                    word,
                    "vez"
                        | "vezes"
                        | "faixa"
                        | "faixas"
                        | "música"
                        | "músicas"
                        | "musica"
                        | "musicas"
                        | "vídeo"
                        | "vídeos"
                        | "video"
                        | "videos"
                        | "episódio"
                        | "episódios"
                        | "episodio"
                        | "episodios"
                        | "público"
                        | "publico"
                        | "play"
                        | "plays"
                        | "played"
                        | "view"
                        | "views"
                        | "viewed"
                        | "listener"
                        | "listeners"
                        | "audience"
                        | "subscriber"
                        | "subscribers"
                        | "follower"
                        | "followers"
                        | "stream"
                        | "streams"
                        | "streamed"
                        | "times"
                        | "song"
                        | "songs"
                        | "track"
                        | "tracks"
                        | "episode"
                        | "episodes"
                );
            if is_count_keyword {
                return true;
            }
        }
    }

    false
}

#[derive(Default)]
struct RunMetadataAccumulator {
    verified_artists: Vec<String>,
    verified_album: Option<String>,
    fallback_tokens: Vec<String>,
    duration_text: String,
}

impl RunMetadataAccumulator {
    fn ingest_runs(&mut self, runs: &[Value]) {
        for run in runs {
            let Some(raw) = run.get("text").and_then(|v| v.as_str()) else {
                continue;
            };
            let clean = raw.trim();
            if clean.is_empty() {
                continue;
            }

            if looks_like_duration(clean) {
                self.duration_text = clean.to_string();
                continue;
            }

            match classify_run_nav(run) {
                RunNavKind::Artist => {
                    if !is_non_artist_metadata_token(clean)
                        && !self
                            .verified_artists
                            .iter()
                            .any(|existing| existing.eq_ignore_ascii_case(clean))
                    {
                        self.verified_artists.push(clean.to_string());
                    }
                }
                RunNavKind::Album => {
                    if !is_non_artist_metadata_token(clean) && self.verified_album.is_none() {
                        self.verified_album = Some(clean.to_string());
                    }
                }
                RunNavKind::Other => {
                    if !is_non_artist_metadata_token(clean) {
                        self.fallback_tokens.push(clean.to_string());
                    }
                }
            }
        }
    }

    fn resolve(self, context_artist: Option<&str>) -> (String, String, String) {
        let mut fallback_iter = self.fallback_tokens.into_iter();

        let artist = if !self.verified_artists.is_empty() {
            self.verified_artists.join(", ")
        } else if let Some(first_fb) = fallback_iter.next() {
            first_fb
        } else if let Some(ctx) = context_artist
            .map(|s| s.trim())
            .filter(|s| !s.is_empty() && !is_non_artist_metadata_token(s))
        {
            ctx.to_string()
        } else {
            "YouTube Music".to_string()
        };

        let album = if let Some(alb) = self.verified_album {
            alb
        } else {
            fallback_iter
                .find(|tok| {
                    tok != &artist
                        && !self
                            .verified_artists
                            .iter()
                            .any(|a| a.eq_ignore_ascii_case(tok))
                })
                .unwrap_or_default()
        };

        (artist, album, self.duration_text)
    }
}

fn extract_card_shelf_artist(card: &Value) -> Option<&str> {
    let title = card
        .pointer("/title/runs/0/text")
        .and_then(|v| v.as_str())
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())?;

    if is_non_artist_metadata_token(title) {
        return None;
    }

    let has_artist_nav = card
        .pointer("/title/runs/0")
        .map(classify_run_nav)
        == Some(RunNavKind::Artist)
        || card
            .pointer(
                "/onTap/browseEndpoint/browseEndpointContextSupportedConfigs/browseEndpointContextMusicConfig/pageType",
            )
            .and_then(|v| v.as_str())
            .is_some_and(|p| p == "MUSIC_PAGE_TYPE_ARTIST" || p == "MUSIC_PAGE_TYPE_USER_CHANNEL");

    let subtitle_is_artist = card
        .pointer("/subtitle/runs")
        .and_then(|v| v.as_array())
        .is_some_and(|runs| {
            runs.iter().any(|r| {
                r.get("text")
                    .and_then(|t| t.as_str())
                    .map(|s| s.trim().to_lowercase())
                    .is_some_and(|s| s == "artist" || s == "artista")
            })
        });

    if has_artist_nav || subtitle_is_artist {
        Some(title)
    } else {
        None
    }
}

fn collect_tracks_recursive(node: &Value, out: &mut Vec<TrackItem>) {
    collect_tracks_recursive_with_context(node, None, out);
}

fn collect_tracks_recursive_with_context(
    node: &Value,
    context_artist: Option<&str>,
    out: &mut Vec<TrackItem>,
) {
    match node {
        Value::Object(map) => {
            if let Some(card) = map.get("musicCardShelfRenderer") {
                let card_context = extract_card_shelf_artist(card).or(context_artist);
                if let Some(contents) = card.get("contents") {
                    collect_tracks_recursive_with_context(contents, card_context, out);
                }
                return;
            }
            if let Some(renderer) = map.get("playlistPanelVideoRenderer") {
                if let Some(track) = parse_playlist_panel_video_track(renderer) {
                    out.push(track);
                }
                return;
            }
            if let Some(renderer) = map.get("musicResponsiveListItemRenderer") {
                if let Some(track) =
                    parse_responsive_list_item_track_with_context(renderer, context_artist)
                {
                    out.push(track);
                }
                return;
            }
            if let Some(renderer) = map.get("musicTwoRowItemRenderer") {
                if let Some(track) = try_parse_two_row_track_with_context(renderer, context_artist)
                {
                    out.push(track);
                }
                return;
            }
            for val in map.values() {
                collect_tracks_recursive_with_context(val, context_artist, out);
            }
        }
        Value::Array(arr) => {
            for item in arr {
                collect_tracks_recursive_with_context(item, context_artist, out);
            }
        }
        _ => {}
    }
}

fn parse_playlist_panel_video_track(renderer: &Value) -> Option<TrackItem> {
    let video_id = renderer
        .get("videoId")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .or_else(|| find_first_string_key(renderer, "videoId"))?;

    if video_id.is_empty() {
        return None;
    }

    let title = renderer
        .pointer("/title/runs/0/text")
        .and_then(|v| v.as_str())
        .or_else(|| {
            renderer
                .pointer("/title/simpleText")
                .and_then(|v| v.as_str())
        })
        .map(|s| s.trim().to_string())?;

    if title.is_empty() {
        return None;
    }

    let artist = renderer
        .pointer("/longBylineText/runs/0/text")
        .and_then(|v| v.as_str())
        .or_else(|| {
            renderer
                .pointer("/shortBylineText/runs/0/text")
                .and_then(|v| v.as_str())
        })
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "YouTube Music Radio".to_string());

    let raw_duration = renderer
        .pointer("/lengthText/runs/0/text")
        .and_then(|v| v.as_str())
        .or_else(|| {
            renderer
                .pointer("/lengthText/simpleText")
                .and_then(|v| v.as_str())
        })
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let (duration_text, duration_secs) = match raw_duration {
        Some(text) => match parse_duration_secs(&text) {
            Some(secs) => (text, secs),
            None => (String::new(), 0.0),
        },
        None => (String::new(), 0.0),
    };

    let thumbnail_url =
        extract_best_thumbnail(renderer).unwrap_or_else(|| fallback_ytimg_thumbnail(&video_id));

    Some(TrackItem {
        video_id,
        title,
        artist,
        album: "Rádio Automática".to_string(),
        duration_text,
        duration_secs,
        thumbnail_url,
    })
}

#[cfg_attr(not(test), allow(dead_code))]
fn parse_responsive_list_item_track(renderer: &Value) -> Option<TrackItem> {
    parse_responsive_list_item_track_with_context(renderer, None)
}

fn parse_responsive_list_item_track_with_context(
    renderer: &Value,
    context_artist: Option<&str>,
) -> Option<TrackItem> {
    let playlist_item_video_id = renderer
        .pointer("/playlistItemData/videoId")
        .and_then(|v| v.as_str())
        .map(|s| s.trim())
        .filter(|s| !s.is_empty());

    // Reject non-track browse rows (Artist, Album, Playlist, User Channel, Podcast) when
    // playlistItemData.videoId is absent so menu radio videoIds cannot turn them into fake tracks.
    if playlist_item_video_id.is_none() {
        if let Some(page_type) = extract_browse_page_type(renderer) {
            if is_non_track_page_type(page_type) {
                return None;
            }
        }
    }

    let video_id = playlist_item_video_id
        .map(|s| s.to_string())
        .or_else(|| find_first_string_key(renderer, "videoId"))?;

    if video_id.trim().is_empty() {
        return None;
    }

    let flex_cols = renderer.get("flexColumns").and_then(|v| v.as_array())?;
    let title = flex_cols
        .first()
        .and_then(|c| c.pointer("/musicResponsiveListItemFlexColumnRenderer/text/runs/0/text"))
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())?;

    if title.is_empty() {
        return None;
    }

    let mut meta = RunMetadataAccumulator::default();

    // Parse metadata runs from secondary flex columns
    for col in flex_cols.iter().skip(1) {
        if let Some(runs) = col
            .pointer("/musicResponsiveListItemFlexColumnRenderer/text/runs")
            .and_then(|v| v.as_array())
        {
            meta.ingest_runs(runs);
        }
    }

    let (artist, album, mut duration_text) = meta.resolve(context_artist);

    // Check fixedColumns for explicit duration
    if duration_text.is_empty() {
        if let Some(fixed_text) = renderer
            .pointer("/fixedColumns/0/musicResponsiveListItemFixedColumnRenderer/text/runs/0/text")
            .and_then(|v| v.as_str())
        {
            if looks_like_duration(fixed_text.trim()) {
                duration_text = fixed_text.trim().to_string();
            }
        }
    }

    let (duration_text, duration_secs) = if !duration_text.is_empty() {
        match parse_duration_secs(&duration_text) {
            Some(secs) => (duration_text, secs),
            None => (String::new(), 0.0),
        }
    } else {
        (String::new(), 0.0)
    };

    let thumbnail_url =
        extract_best_thumbnail(renderer).unwrap_or_else(|| fallback_ytimg_thumbnail(&video_id));

    Some(TrackItem {
        video_id,
        title,
        artist,
        album,
        duration_text,
        duration_secs,
        thumbnail_url,
    })
}

#[cfg_attr(not(test), allow(dead_code))]
fn try_parse_two_row_track(renderer: &Value) -> Option<TrackItem> {
    try_parse_two_row_track_with_context(renderer, None)
}

fn try_parse_two_row_track_with_context(
    renderer: &Value,
    context_artist: Option<&str>,
) -> Option<TrackItem> {
    let watch_video_id = renderer
        .pointer("/navigationEndpoint/watchEndpoint/videoId")
        .and_then(|v| v.as_str())
        .map(|s| s.trim())
        .filter(|s| !s.is_empty());

    if watch_video_id.is_none() {
        let non_track_page = extract_browse_page_type(renderer)
            .or_else(|| renderer.pointer("/title/runs/0").and_then(extract_browse_page_type));
        if let Some(page_type) = non_track_page {
            if is_non_track_page_type(page_type) {
                return None;
            }
        }
    }

    let video_id = watch_video_id
        .map(|s| s.to_string())
        .or_else(|| find_first_string_key(renderer, "videoId"))?;

    if video_id.trim().is_empty() {
        return None;
    }

    let title = renderer
        .pointer("/title/runs/0/text")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())?;

    if title.is_empty() {
        return None;
    }

    let mut meta = RunMetadataAccumulator::default();

    if let Some(runs) = renderer
        .pointer("/subtitle/runs")
        .and_then(|v| v.as_array())
    {
        meta.ingest_runs(runs);
    }

    let (artist, album, mut duration_text) = meta.resolve(context_artist);

    // Also inspect thumbnailOverlay / thumbnailOverlays for a duration badge if subtitle didn't include one
    if duration_text.is_empty() {
        for overlay_key in ["thumbnailOverlay", "thumbnailOverlays"] {
            if let Some(overlay_node) = renderer.get(overlay_key) {
                if let Some(found_dur) = find_duration_token_recursive(overlay_node) {
                    duration_text = found_dur;
                    break;
                }
            }
        }
    }

    let (duration_text, duration_secs) = if !duration_text.is_empty() {
        match parse_duration_secs(&duration_text) {
            Some(secs) => (duration_text, secs),
            None => (String::new(), 0.0),
        }
    } else {
        (String::new(), 0.0)
    };

    let thumbnail_url =
        extract_best_thumbnail(renderer).unwrap_or_else(|| fallback_ytimg_thumbnail(&video_id));

    Some(TrackItem {
        video_id,
        title,
        artist,
        album,
        duration_text,
        duration_secs,
        thumbnail_url,
    })
}

fn find_duration_token_recursive(node: &Value) -> Option<String> {
    match node {
        Value::String(s) => {
            let trimmed = s.trim();
            if looks_like_duration(trimmed) {
                Some(trimmed.to_string())
            } else {
                None
            }
        }
        Value::Object(map) => {
            for val in map.values() {
                if let Some(found) = find_duration_token_recursive(val) {
                    return Some(found);
                }
            }
            None
        }
        Value::Array(arr) => {
            for item in arr {
                if let Some(found) = find_duration_token_recursive(item) {
                    return Some(found);
                }
            }
            None
        }
        _ => None,
    }
}

fn collect_playlists_recursive(node: &Value, out: &mut Vec<PlaylistItem>) {
    match node {
        Value::Object(map) => {
            if let Some(renderer) = map.get("musicTwoRowItemRenderer") {
                if let Some(pl) = parse_two_row_playlist(renderer) {
                    out.push(pl);
                }
                return;
            }
            if let Some(renderer) = map.get("musicResponsiveListItemRenderer") {
                if let Some(pl) = parse_responsive_playlist(renderer) {
                    out.push(pl);
                }
                return;
            }
            for val in map.values() {
                collect_playlists_recursive(val, out);
            }
        }
        Value::Array(arr) => {
            for item in arr {
                collect_playlists_recursive(item, out);
            }
        }
        _ => {}
    }
}

fn parse_two_row_playlist(renderer: &Value) -> Option<PlaylistItem> {
    let browse_id = renderer
        .pointer("/navigationEndpoint/browseEndpoint/browseId")
        .and_then(|v| v.as_str())
        .or_else(|| {
            renderer
                .pointer("/title/runs/0/navigationEndpoint/browseEndpoint/browseId")
                .and_then(|v| v.as_str())
        })?;

    if !browse_id.starts_with("VL")
        && !browse_id.starts_with("PL")
        && !browse_id.starts_with("RD")
        && !browse_id.starts_with("OLAK")
    {
        return None;
    }

    let title = renderer
        .pointer("/title/runs/0/text")
        .and_then(|v| v.as_str())?
        .trim()
        .to_string();

    let subtitle = renderer
        .pointer("/subtitle/runs")
        .and_then(|v| v.as_array())
        .map(|runs| {
            runs.iter()
                .filter_map(|r| r.get("text").and_then(|t| t.as_str()))
                .collect::<Vec<_>>()
                .join("")
        })
        .unwrap_or_else(|| "Playlist do YouTube Music".to_string());

    let thumbnail_url = extract_best_thumbnail(renderer).unwrap_or_default();

    Some(PlaylistItem {
        playlist_id: browse_id.to_string(),
        title,
        subtitle: subtitle.clone(),
        track_count_text: subtitle,
        thumbnail_url,
    })
}

fn parse_responsive_playlist(renderer: &Value) -> Option<PlaylistItem> {
    let browse_id = renderer
        .pointer("/navigationEndpoint/browseEndpoint/browseId")
        .and_then(|v| v.as_str())?;

    if !browse_id.starts_with("VL") && !browse_id.starts_with("PL") {
        return None;
    }

    let title = renderer
        .pointer("/flexColumns/0/musicResponsiveListItemFlexColumnRenderer/text/runs/0/text")
        .and_then(|v| v.as_str())?
        .trim()
        .to_string();

    let subtitle = renderer
        .pointer("/flexColumns/1/musicResponsiveListItemFlexColumnRenderer/text/runs")
        .and_then(|v| v.as_array())
        .map(|runs| {
            runs.iter()
                .filter_map(|r| r.get("text").and_then(|t| t.as_str()))
                .collect::<Vec<_>>()
                .join("")
        })
        .unwrap_or_else(|| "Playlist do YouTube Music".to_string());

    let thumbnail_url = extract_best_thumbnail(renderer).unwrap_or_default();

    Some(PlaylistItem {
        playlist_id: browse_id.to_string(),
        title,
        subtitle: subtitle.clone(),
        track_count_text: subtitle,
        thumbnail_url,
    })
}

fn find_first_string_key(node: &Value, target_key: &str) -> Option<String> {
    match node {
        Value::Object(map) => {
            if let Some(val) = map.get(target_key).and_then(|v| v.as_str()) {
                let trimmed = val.trim();
                if !trimmed.is_empty() {
                    return Some(trimmed.to_string());
                }
            }
            for val in map.values() {
                if let Some(found) = find_first_string_key(val, target_key) {
                    return Some(found);
                }
            }
            None
        }
        Value::Array(arr) => {
            for item in arr {
                if let Some(found) = find_first_string_key(item, target_key) {
                    return Some(found);
                }
            }
            None
        }
        _ => None,
    }
}

fn is_trusted_thumbnail_url(url: &str) -> bool {
    let Ok(parsed) = reqwest::Url::parse(url) else {
        return false;
    };
    if parsed.scheme() != "https" {
        return false;
    }
    let Some(host) = parsed.host_str() else {
        return false;
    };
    host == "www.gstatic.com"
        || host == "ytimg.com"
        || host.ends_with(".ytimg.com")
        || host == "ggpht.com"
        || host.ends_with(".ggpht.com")
        || host == "googleusercontent.com"
        || host.ends_with(".googleusercontent.com")
}

fn normalize_thumbnail_url(url: &str) -> String {
    let Ok(parsed) = reqwest::Url::parse(url) else {
        return url.to_string();
    };
    let host = parsed.host_str().unwrap_or("");
    let is_google_resize_host = host == "lh3.googleusercontent.com"
        || host == "yt3.ggpht.com"
        || host.ends_with(".googleusercontent.com")
        || host.ends_with(".ggpht.com");
    if !is_google_resize_host {
        return url.to_string();
    }

    let last_slash = url.rfind('/').unwrap_or(0);
    let tail = &url[last_slash..];
    if let Some(rel_eq) = tail.find("=w") {
        let abs_eq = last_slash + rel_eq;
        let after_w = &url[abs_eq + 2..];
        let w_digits: String = after_w.chars().take_while(|c| c.is_ascii_digit()).collect();
        if !w_digits.is_empty() {
            let after_w_digits = &after_w[w_digits.len()..];
            if let Some(after_h) = after_w_digits.strip_prefix("-h") {
                let h_digits: String = after_h.chars().take_while(|c| c.is_ascii_digit()).collect();
                if !h_digits.is_empty() {
                    let w: u64 = w_digits.parse().unwrap_or(0);
                    let h: u64 = h_digits.parse().unwrap_or(0);
                    if w > 320 || h > 320 {
                        return format!("{}=w226-h226-l90-rj", &url[..abs_eq]);
                    }
                }
            }
        }
    }

    url.to_string()
}

fn fallback_ytimg_thumbnail(video_id: &str) -> String {
    let trimmed = video_id.trim();
    if is_valid_identifier(trimmed, 32) {
        format!("https://i.ytimg.com/vi/{trimmed}/hqdefault.jpg")
    } else {
        String::new()
    }
}

fn extract_best_thumbnail(node: &Value) -> Option<String> {
    let pointers = [
        "/thumbnail/musicThumbnailRenderer/thumbnail/thumbnails",
        "/thumbnailRenderer/musicThumbnailRenderer/thumbnail/thumbnails",
        "/thumbnail/thumbnails",
    ];
    for ptr in pointers {
        if let Some(arr) = node.pointer(ptr).and_then(|v| v.as_array()) {
            let candidates: Vec<(&str, Option<u64>)> = arr
                .iter()
                .filter_map(|item| {
                    let url = item.get("url").and_then(|u| u.as_str())?;
                    if !is_trusted_thumbnail_url(url) {
                        return None;
                    }
                    let width = item.get("width").and_then(|w| w.as_u64());
                    Some((url, width))
                })
                .collect();

            if candidates.is_empty() {
                continue;
            }

            // 1. Prefer the first medium-resolution thumbnail (180px..=320px) to keep WebView texture RAM low
            if let Some((url, _)) = candidates
                .iter()
                .find(|(_, w)| w.is_some_and(|px| (180..=320).contains(&px)))
            {
                return Some(normalize_thumbnail_url(url));
            }

            // 2. Otherwise pick the candidate whose width is closest to 226px
            if let Some((url, _)) = candidates
                .iter()
                .filter_map(|(u, w)| w.map(|px| (*u, px.abs_diff(226))))
                .min_by_key(|(_, diff)| *diff)
            {
                return Some(normalize_thumbnail_url(url));
            }

            // 3. If no width metadata is present, fall back to the last valid thumbnail
            if let Some((url, _)) = candidates.last() {
                return Some(normalize_thumbnail_url(url));
            }
        }
    }
    None
}

pub fn looks_like_duration(text: &str) -> bool {
    parse_duration_secs(text).is_some()
}

pub fn parse_duration_secs(text: &str) -> Option<f64> {
    let parts: Vec<&str> = text.trim().split(':').collect();
    if parts.len() < 2 || parts.len() > 3 {
        return None;
    }
    let mut total_secs: f64 = 0.0;
    for part in parts {
        if part.is_empty() || !part.chars().all(|c| c.is_ascii_digit()) {
            return None;
        }
        let val: f64 = part.parse().ok()?;
        total_secs = total_secs * 60.0 + val;
    }
    if total_secs > 0.0 {
        Some(total_secs)
    } else {
        None
    }
}

fn deduplicate_tracks(tracks: &mut Vec<TrackItem>) {
    let mut seen = HashSet::new();
    tracks.retain(|t| seen.insert(t.video_id.clone()));
}

fn deduplicate_playlists(playlists: &mut Vec<PlaylistItem>) {
    let mut seen = HashSet::new();
    playlists.retain(|p| seen.insert(p.playlist_id.clone()));
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_parse_lrc_lyrics_offset_and_extended_timestamps() {
        let lrc = "[offset:2500]
[00:05.00] First line shifted to 2.5s
[00:01.00] Clamped to zero
[01:02:03.50] Hour format line
[02:10:25] Centisecond colon format
[00:10,75] Comma decimal separator
";
        let parsed = parse_lrc_lyrics(lrc);
        assert_eq!(parsed.len(), 5);

        // Sorted ascending by time_secs
        assert_eq!(parsed[0].text, "Clamped to zero");
        assert!((parsed[0].time_secs.unwrap() - 0.0).abs() < 1e-6);

        assert_eq!(parsed[1].text, "First line shifted to 2.5s");
        assert!((parsed[1].time_secs.unwrap() - 2.5).abs() < 1e-6);

        assert_eq!(parsed[2].text, "Comma decimal separator");
        assert!((parsed[2].time_secs.unwrap() - 8.25).abs() < 1e-6);

        assert_eq!(parsed[3].text, "Centisecond colon format");
        // (2*60 + 10 + 0.25) - 2.5 = 127.75
        assert!((parsed[3].time_secs.unwrap() - 127.75).abs() < 1e-6);

        assert_eq!(parsed[4].text, "Hour format line");
        // (3600 + 120 + 3.5) - 2.5 = 3721.0
        assert!((parsed[4].time_secs.unwrap() - 3721.0).abs() < 1e-6);

        // Negative offset shifts timestamps later
        let neg_offset = "[offset:-1500]
[00:10.00] Delayed line";
        let parsed_neg = parse_lrc_lyrics(neg_offset);
        assert_eq!(parsed_neg.len(), 1);
        assert!((parsed_neg[0].time_secs.unwrap() - 11.5).abs() < 1e-6);
    }

    #[test]
    fn test_parse_lrc_lyrics_invalid_tags_sorting_and_trailing_notes() {
        let lrc = "Plain line with no timestamp
[unclosed bracket line
[not_a_time] Invalid non-colon tag
[ar:Some Artist]
[ti:Some Title]
[offset:invalid_ms]
[-01:00.00] Negative minute
[00:-05.00] Negative second
[1:2:3:4] Too many colons
[00:30.00] Second chronologically
[00:15.00] First chronologically
[00:20.00]
[00:40.00]
[00:45.00]
";
        let parsed = parse_lrc_lyrics(lrc);
        // Trailing empty "♪" lines at 40s and 45s are stripped; middle "♪" at 20s is preserved
        assert_eq!(parsed.len(), 3);
        assert_eq!(parsed[0].text, "First chronologically");
        assert!((parsed[0].time_secs.unwrap() - 15.0).abs() < 1e-6);
        assert_eq!(parsed[1].text, "♪");
        assert!((parsed[1].time_secs.unwrap() - 20.0).abs() < 1e-6);
        assert_eq!(parsed[2].text, "Second chronologically");
        assert!((parsed[2].time_secs.unwrap() - 30.0).abs() < 1e-6);
    }

    #[test]
    fn test_sanitize_track_title_for_lyrics() {
        assert_eq!(
            sanitize_track_title_for_lyrics("  Blinding Lights (Official Audio)  "),
            "Blinding Lights"
        );
        assert_eq!(
            sanitize_track_title_for_lyrics("Nightcall [official music video] [HD]"),
            "Nightcall"
        );
        assert_eq!(
            sanitize_track_title_for_lyrics("Resonance (Official Lyric Video) [4K]"),
            "Resonance"
        );
        assert_eq!(
            sanitize_track_title_for_lyrics("Song Name (Lyrics) [Audio]"),
            "Song Name"
        );
        assert_eq!(
            sanitize_track_title_for_lyrics("Midnight City (Eric Prydz Remix)"),
            "Midnight City (Eric Prydz Remix)"
        );
        // Multi-byte Unicode characters (e.g. Turkish İ which expands under Unicode to_lowercase) must not panic
        assert_eq!(
            sanitize_track_title_for_lyrics("İstanbul Nights (Official Video)"),
            "İstanbul Nights"
        );
    }

    #[test]
    fn test_thumbnail_selection_normalization_and_validation() {
        // Medium resolution (180..=320) is preferred over tiny (60) and huge (1200)
        let node = json!({
            "thumbnail": {
                "thumbnails": [
                    { "url": "https://lh3.googleusercontent.com/a=w60-h60-l90-rj", "width": 60 },
                    { "url": "https://lh3.googleusercontent.com/a=w226-h226-l90-rj", "width": 226 },
                    { "url": "https://lh3.googleusercontent.com/a=w1200-h1200-l90-rj", "width": 1200 }
                ]
            }
        });
        assert_eq!(
            extract_best_thumbnail(&node).as_deref(),
            Some("https://lh3.googleusercontent.com/a=w226-h226-l90-rj")
        );

        // Oversized Google thumbnail gets normalized down to =w226-h226-l90-rj
        let oversized = json!({
            "thumbnail": {
                "thumbnails": [
                    { "url": "https://lh3.googleusercontent.com/b=w544-h544-l90-rj", "width": 544 },
                    { "url": "https://yt3.ggpht.com/b=w1200-h1200-p-l90-rj", "width": 1200 }
                ]
            }
        });
        assert_eq!(
            extract_best_thumbnail(&oversized).as_deref(),
            Some("https://lh3.googleusercontent.com/b=w226-h226-l90-rj")
        );

        // Untrusted or HTTP URLs are rejected
        let untrusted = json!({
            "thumbnail": {
                "thumbnails": [
                    { "url": "http://lh3.googleusercontent.com/x=w226-h226", "width": 226 },
                    { "url": "https://evil.example.com/thumb.jpg", "width": 226 }
                ]
            }
        });
        assert_eq!(extract_best_thumbnail(&untrusted), None);

        // Fallback ytimg URL validates video_id before interpolation
        assert_eq!(
            fallback_ytimg_thumbnail("MV_3Dpw-BRY"),
            "https://i.ytimg.com/vi/MV_3Dpw-BRY/hqdefault.jpg"
        );
        assert_eq!(fallback_ytimg_thumbnail("../evil/path"), "");
    }

    #[test]
    fn test_is_valid_identifier() {
        assert!(is_valid_identifier("MV_3Dpw-BRY", 32));
        assert!(is_valid_identifier(
            "VLPL4fGSI1pDJn6puJdseH2Rt9sMvt9E2M4i",
            64
        ));
        assert!(!is_valid_identifier("", 32));
        assert!(!is_valid_identifier("abcde", 4));
        assert!(is_valid_identifier("abcd", 4));
        assert!(!is_valid_identifier("id with space", 32));
        assert!(!is_valid_identifier("id/path?x=1", 32));
        assert!(!is_valid_identifier("música", 32));
    }

    #[test]
    fn test_deduplicate_tracks_and_playlists() {
        let mk_track = |vid: &str, title: &str| TrackItem {
            video_id: vid.to_string(),
            title: title.to_string(),
            artist: "Artist".to_string(),
            album: "Album".to_string(),
            duration_text: "3:00".to_string(),
            duration_secs: 180.0,
            thumbnail_url: String::new(),
        };
        let mut tracks = vec![
            mk_track("v1", "First v1"),
            mk_track("v2", "First v2"),
            mk_track("v1", "Duplicate v1"),
            mk_track("v3", "First v3"),
            mk_track("v2", "Duplicate v2"),
        ];
        deduplicate_tracks(&mut tracks);
        let ids: Vec<&str> = tracks.iter().map(|t| t.video_id.as_str()).collect();
        assert_eq!(ids, vec!["v1", "v2", "v3"]);
        assert_eq!(tracks[0].title, "First v1");

        let mk_pl = |pid: &str, title: &str| PlaylistItem {
            playlist_id: pid.to_string(),
            title: title.to_string(),
            subtitle: String::new(),
            track_count_text: String::new(),
            thumbnail_url: String::new(),
        };
        let mut playlists = vec![
            mk_pl("PL1", "One"),
            mk_pl("PL2", "Two"),
            mk_pl("PL1", "One dup"),
        ];
        deduplicate_playlists(&mut playlists);
        let pids: Vec<&str> = playlists.iter().map(|p| p.playlist_id.as_str()).collect();
        assert_eq!(pids, vec!["PL1", "PL2"]);
    }

    #[test]
    fn test_parse_lrclib_record_synced_plain_and_empty() {
        // Synced lyrics take precedence over plainLyrics
        let synced_record = json!({
            "syncedLyrics": "[00:05.00] Synced line 1
        [00:10.00] Synced line 2",
            "plainLyrics": "Plain line 1
        Plain line 2"
        });
        let (lines, is_synced) = parse_lrclib_record(&synced_record).unwrap();
        assert!(is_synced);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].text, "Synced line 1");
        assert_eq!(lines[0].time_secs, Some(5.0));

        // Falls back to plainLyrics if syncedLyrics yields no valid timestamps
        let fallback_record = json!({
            "syncedLyrics": "[ar:Only Metadata]",
            "plainLyrics": "  First plain line

  Second plain line
"
        });
        let (plain_lines, is_synced_fb) = parse_lrclib_record(&fallback_record).unwrap();
        assert!(!is_synced_fb);
        assert_eq!(plain_lines.len(), 2);
        assert_eq!(plain_lines[0].text, "First plain line");
        assert_eq!(plain_lines[0].time_secs, None);
        assert_eq!(plain_lines[1].text, "Second plain line");

        // Empty / missing lyrics returns None
        let empty_record = json!({
            "syncedLyrics": "",
            "plainLyrics": "
        "
        });
        assert!(parse_lrclib_record(&empty_record).is_none());
        assert!(parse_lrclib_record(&json!({})).is_none());
    }

    #[test]
    fn test_parse_responsive_list_item_track_and_edge_cases() {
        let renderer = json!({
            "playlistItemData": { "videoId": "MV_3Dpw-BRY" },
            "flexColumns": [
                {
                    "musicResponsiveListItemFlexColumnRenderer": {
                        "text": { "runs": [{ "text": "Nightcall" }] }
                    }
                },
                {
                    "musicResponsiveListItemFlexColumnRenderer": {
                        "text": {
                            "runs": [
                                { "text": "Kavinsky" },
                                { "text": " • " },
                                { "text": "OutRun" },
                                { "text": " • " },
                                { "text": "4:18" }
                            ]
                        }
                    }
                }
            ],
            "thumbnail": {
                "musicThumbnailRenderer": {
                    "thumbnail": {
                        "thumbnails": [
                            { "url": "https://lh3.googleusercontent.com/small.jpg" },
                            { "url": "https://lh3.googleusercontent.com/large.jpg" }
                        ]
                    }
                }
            }
        });

        let track = parse_responsive_list_item_track(&renderer).expect("valid track should parse");
        assert_eq!(track.video_id, "MV_3Dpw-BRY");
        assert_eq!(track.title, "Nightcall");
        assert_eq!(track.artist, "Kavinsky");
        assert_eq!(track.album, "OutRun");
        assert_eq!(track.duration_text, "4:18");
        assert!((track.duration_secs - 258.0).abs() < 1e-6);
        assert_eq!(
            track.thumbnail_url,
            "https://lh3.googleusercontent.com/large.jpg"
        );

        // Fixed column duration + missing artist defaults
        let minimal_renderer = json!({
            "playlistItemData": { "videoId": "abc12345678" },
            "flexColumns": [
                {
                    "musicResponsiveListItemFlexColumnRenderer": {
                        "text": { "runs": [{ "text": "Instrumental" }] }
                    }
                }
            ],
            "fixedColumns": [
                {
                    "musicResponsiveListItemFixedColumnRenderer": {
                        "text": { "runs": [{ "text": "2:05" }] }
                    }
                }
            ]
        });
        let minimal = parse_responsive_list_item_track(&minimal_renderer).unwrap();
        assert_eq!(minimal.artist, "YouTube Music");
        assert_eq!(minimal.duration_text, "2:05");
        assert!((minimal.duration_secs - 125.0).abs() < 1e-6);
        assert_eq!(
            minimal.thumbnail_url,
            "https://i.ytimg.com/vi/abc12345678/hqdefault.jpg"
        );

        // Invalid renderers return None
        assert!(parse_responsive_list_item_track(&json!({})).is_none());
        assert!(parse_responsive_list_item_track(&json!({
            "playlistItemData": { "videoId": "   " },
            "flexColumns": []
        }))
        .is_none());
        assert!(parse_responsive_list_item_track(&json!({
            "playlistItemData": { "videoId": "valid123456" },
            "flexColumns": [{
                "musicResponsiveListItemFlexColumnRenderer": {
                    "text": { "runs": [{ "text": "   " }] }
                }
            }]
        }))
        .is_none());
    }

    #[test]
    fn test_extract_home_sections_from_innertube_fixture() {
        let fixture = json!({
            "contents": {
                "singleColumnBrowseResultsRenderer": {
                    "tabs": [{
                        "tabRenderer": {
                            "content": {
                                "sectionListRenderer": {
                                    "contents": [
                                        {
                                            "musicCarouselShelfRenderer": {
                                                "header": {
                                                    "musicCarouselShelfBasicHeaderRenderer": {
                                                        "title": { "runs": [{ "text": "Quick Picks" }] }
                                                    }
                                                },
                                                "contents": [
                                                    {
                                                        "musicResponsiveListItemRenderer": {
                                                            "playlistItemData": { "videoId": "vid00000001" },
                                                            "flexColumns": [
                                                                { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Track One" }] } } },
                                                                { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Artist A" }, { "text": "3:10" }] } } }
                                                            ]
                                                        }
                                                    },
                                                    {
                                                        // Duplicate video_id in same shelf should be deduplicated
                                                        "musicResponsiveListItemRenderer": {
                                                            "playlistItemData": { "videoId": "vid00000001" },
                                                            "flexColumns": [
                                                                { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Track One Dup" }] } } }
                                                            ]
                                                        }
                                                    },
                                                    {
                                                        "musicTwoRowItemRenderer": {
                                                            "navigationEndpoint": { "watchEndpoint": { "videoId": "vid00000002" } },
                                                            "title": { "runs": [{ "text": "Track Two" }] },
                                                            "subtitle": { "runs": [{ "text": "Song" }, { "text": " • " }, { "text": "Artist B" }] },
                                                            "thumbnailOverlay": {
                                                                "badge": { "text": "4:05" }
                                                            }
                                                        }
                                                    }
                                                ]
                                            }
                                        },
                                        {
                                            "musicShelfRenderer": {
                                                "title": { "runs": [{ "text": "Empty Shelf Ignored" }] },
                                                "contents": []
                                            }
                                        }
                                    ]
                                }
                            }
                        }
                    }]
                }
            }
        });

        let sections = extract_home_sections(&fixture);
        assert_eq!(sections.len(), 1);
        assert_eq!(sections[0].title, "Quick Picks");
        assert_eq!(sections[0].items.len(), 2);
        assert_eq!(sections[0].items[0].video_id, "vid00000001");
        assert_eq!(sections[0].items[0].artist, "Artist A");
        assert_eq!(sections[0].items[1].video_id, "vid00000002");
        assert_eq!(sections[0].items[1].artist, "Artist B");
        assert_eq!(sections[0].items[1].duration_text, "4:05");

        // Fallback flat track extraction when no shelf renderer is present
        let flat_fixture = json!({
            "items": [{
                "playlistPanelVideoRenderer": {
                    "videoId": "vid00000003",
                    "title": { "simpleText": "Radio Track" },
                    "longBylineText": { "runs": [{ "text": "Radio Artist" }] },
                    "lengthText": { "simpleText": "1:02:03" }
                }
            }]
        });
        let flat_sections = extract_home_sections(&flat_fixture);
        assert_eq!(flat_sections.len(), 1);
        assert_eq!(flat_sections[0].title, "Destaques do YouTube Music");
        assert_eq!(flat_sections[0].items.len(), 1);
        assert!((flat_sections[0].items[0].duration_secs - 3723.0).abs() < 1e-6);

        assert!(extract_home_sections(&json!({})).is_empty());
    }

    #[test]
    fn test_resolve_search_filter_params_and_duration_parsing() {
        assert_eq!(resolve_search_filter_params(None), None);
        assert_eq!(resolve_search_filter_params(Some("all")), None);
        assert_eq!(resolve_search_filter_params(Some("tudo")), None);
        assert!(resolve_search_filter_params(Some("songs")).is_some());
        assert!(resolve_search_filter_params(Some(" Músicas ")).is_some());
        assert!(resolve_search_filter_params(Some("videos")).is_some());
        assert!(resolve_search_filter_params(Some("álbuns")).is_some());
        assert!(resolve_search_filter_params(Some("artistas")).is_some());
        assert!(resolve_search_filter_params(Some("playlists")).is_some());
        assert_eq!(resolve_search_filter_params(Some("unknown")), None);

        assert_eq!(parse_duration_secs("3:45"), Some(225.0));
        assert_eq!(parse_duration_secs("1:02:03"), Some(3723.0));
        assert_eq!(parse_duration_secs("0:00"), None);
        assert_eq!(parse_duration_secs("45"), None);
        assert_eq!(parse_duration_secs("3:ab"), None);
        assert!(looks_like_duration("4:18"));
        assert!(!looks_like_duration("Kavinsky"));
    }

    #[test]
    fn test_build_radio_next_payloads() {
        let payloads = build_radio_next_payloads("abc123XYZ_-");
        assert_eq!(payloads.len(), 3);

        // Attempt 1: RDAMVM + params "wAEB"
        assert_eq!(payloads[0]["videoId"], "abc123XYZ_-");
        assert_eq!(payloads[0]["playlistId"], "RDAMVMabc123XYZ_-");
        assert_eq!(payloads[0]["params"], "wAEB");
        assert_eq!(payloads[0]["isAudioOnly"], true);
        assert_eq!(payloads[0]["enablePersistentPlaylistPanel"], true);

        // Attempt 2: RDAMVM without params
        assert_eq!(payloads[1]["videoId"], "abc123XYZ_-");
        assert_eq!(payloads[1]["playlistId"], "RDAMVMabc123XYZ_-");
        assert!(payloads[1].get("params").is_none());
        assert_eq!(payloads[1]["isAudioOnly"], true);
        assert_eq!(payloads[1]["enablePersistentPlaylistPanel"], true);

        // Attempt 3: RD fallback without params
        assert_eq!(payloads[2]["videoId"], "abc123XYZ_-");
        assert_eq!(payloads[2]["playlistId"], "RDabc123XYZ_-");
        assert!(payloads[2].get("params").is_none());
        assert_eq!(payloads[2]["isAudioOnly"], true);
        assert_eq!(payloads[2]["enablePersistentPlaylistPanel"], true);
    }

    #[test]
    fn test_extract_related_browse_id() {
        let next_response = json!({
            "contents": {
                "singleColumnMusicWatchNextResultsRenderer": {
                    "tabbedRenderer": {
                        "watchNextTabbedResultsRenderer": {
                            "tabs": [
                                {
                                    "tabRenderer": {
                                        "title": "Up next",
                                        "content": {}
                                    }
                                },
                                {
                                    "tabRenderer": {
                                        "title": "Lyrics",
                                        "endpoint": {
                                            "browseEndpoint": {
                                                "browseId": "MPLYt_lyrics_123"
                                            }
                                        }
                                    }
                                },
                                {
                                    "tabRenderer": {
                                        "title": "Related",
                                        "endpoint": {
                                            "browseEndpoint": {
                                                "browseId": "MPTRt_related_987"
                                            }
                                        }
                                    }
                                }
                            ]
                        }
                    }
                }
            }
        });

        assert_eq!(
            extract_related_browse_id(&next_response).as_deref(),
            Some("MPTRt_related_987")
        );

        // Direct MPTRt browseEndpoint anywhere in tree
        let direct = json!({
            "endpoint": {
                "browseEndpoint": {
                    "browseId": "MPTRt_direct_456"
                }
            }
        });
        assert_eq!(
            extract_related_browse_id(&direct).as_deref(),
            Some("MPTRt_direct_456")
        );

        // Absence of Related tab / MPTRt returns None
        let no_related = json!({
            "tabs": [{
                "tabRenderer": {
                    "title": "Lyrics",
                    "endpoint": { "browseEndpoint": { "browseId": "MPLYt_only" } }
                }
            }]
        });
        assert_eq!(extract_related_browse_id(&no_related), None);
    }

    #[test]
    fn test_track_parsers_do_not_fabricate_330_duration() {
        // Two-row card with NO duration must return empty string and 0.0 (never "3:30" / 210.0)
        let two_row_no_dur = json!({
            "navigationEndpoint": { "watchEndpoint": { "videoId": "vidNoDur001" } },
            "title": { "runs": [{ "text": "Ambient Drift" }] },
            "subtitle": { "runs": [{ "text": "Song" }, { "text": " • " }, { "text": "Boards" }] }
        });
        let parsed_two_row =
            try_parse_two_row_track(&two_row_no_dur).expect("two-row card should parse");
        assert_eq!(parsed_two_row.duration_text, "");
        assert_eq!(parsed_two_row.duration_secs, 0.0);

        // Responsive list item with NO duration must return empty string and 0.0
        let responsive_no_dur = json!({
            "playlistItemData": { "videoId": "vidNoDur002" },
            "flexColumns": [
                {
                    "musicResponsiveListItemFlexColumnRenderer": {
                        "text": { "runs": [{ "text": "Unknown Length" }] }
                    }
                },
                {
                    "musicResponsiveListItemFlexColumnRenderer": {
                        "text": { "runs": [{ "text": "Some Artist" }] }
                    }
                }
            ]
        });
        let parsed_resp = parse_responsive_list_item_track(&responsive_no_dur)
            .expect("responsive list item should parse");
        assert_eq!(parsed_resp.duration_text, "");
        assert_eq!(parsed_resp.duration_secs, 0.0);

        // Playlist panel item: supports lengthText/runs/0/text, lengthText/simpleText, and missing duration
        let panel_runs = json!({
            "videoId": "vidPanel001",
            "title": { "runs": [{ "text": "Panel Track Runs" }] },
            "longBylineText": { "runs": [{ "text": "Panel Artist" }] },
            "lengthText": { "runs": [{ "text": "4:12" }] }
        });
        let parsed_panel_runs =
            parse_playlist_panel_video_track(&panel_runs).expect("panel runs should parse");
        assert_eq!(parsed_panel_runs.duration_text, "4:12");
        assert!((parsed_panel_runs.duration_secs - 252.0).abs() < 1e-6);

        let panel_simple = json!({
            "videoId": "vidPanel002",
            "title": { "simpleText": "Panel Track Simple" },
            "shortBylineText": { "runs": [{ "text": "Panel Artist 2" }] },
            "lengthText": { "simpleText": "3:05" }
        });
        let parsed_panel_simple =
            parse_playlist_panel_video_track(&panel_simple).expect("panel simple should parse");
        assert_eq!(parsed_panel_simple.duration_text, "3:05");
        assert!((parsed_panel_simple.duration_secs - 185.0).abs() < 1e-6);

        let panel_no_dur = json!({
            "videoId": "vidPanel003",
            "title": { "runs": [{ "text": "Panel No Duration" }] },
            "longBylineText": { "runs": [{ "text": "Panel Artist 3" }] }
        });
        let parsed_panel_no_dur =
            parse_playlist_panel_video_track(&panel_no_dur).expect("panel no dur should parse");
        assert_eq!(parsed_panel_no_dur.duration_text, "");
        assert_eq!(parsed_panel_no_dur.duration_secs, 0.0);
    }

    #[test]
    fn test_normalize_edit_playlist_id() {
        assert_eq!(
            normalize_edit_playlist_id("VLPLabc123").unwrap(),
            "PLabc123"
        );
        assert_eq!(normalize_edit_playlist_id("PLabc123").unwrap(), "PLabc123");
        assert_eq!(
            normalize_edit_playlist_id("  VLPL_abc-123  ").unwrap(),
            "PL_abc-123"
        );

        assert!(normalize_edit_playlist_id("").is_err());
        assert!(normalize_edit_playlist_id("VL").is_err());
        assert!(normalize_edit_playlist_id("VL../evil").is_err());
        assert!(normalize_edit_playlist_id("PL with spaces").is_err());
        assert!(normalize_edit_playlist_id(&format!("VL{}", "a".repeat(65))).is_err());
    }

    #[tokio::test]
    async fn test_fetch_radio_and_related_invalid_id_return_empty_not_mocks() {
        let radio_empty = fetch_radio_up_next("", None).await.unwrap();
        assert!(radio_empty.is_empty());

        let radio_invalid = fetch_radio_up_next("../bad/id", None).await.unwrap();
        assert!(radio_invalid.is_empty());

        let related_invalid = fetch_related_tracks("../bad/id", None).await.unwrap();
        assert!(related_invalid.is_empty());

        let playlist_invalid = fetch_playlist_tracks("../bad/pl", None).await.unwrap();
        assert!(playlist_invalid.is_empty());
    }

    #[tokio::test]
    async fn test_playlist_write_endpoints_validation() {
        let unauth = AuthSession::default();
        assert!(create_ytm_playlist("My Playlist", "", &unauth)
            .await
            .is_err());
        assert!(add_track_to_ytm_playlist("VLPLabc123", "dQw4w9WgXcQ", &unauth)
            .await
            .is_err());

        let authed = AuthSession {
            is_authenticated: true,
            sapisid: "dummy_sapisid".to_string(),
            cookie_header: "SAPISID=dummy_sapisid".to_string(),
            ..AuthSession::default()
        };
        assert!(create_ytm_playlist("   ", "", &authed).await.is_err());
        assert!(add_track_to_ytm_playlist("VL../bad", "dQw4w9WgXcQ", &authed)
            .await
            .is_err());
        assert!(add_track_to_ytm_playlist("VLPLabc123", "bad id!", &authed)
            .await
            .is_err());
    }

    #[test]
    fn test_base_context_for_lang_defaults_to_en_and_switches_to_pt() {
        let en_ctx = base_context_for_lang("en");
        assert_eq!(en_ctx["client"]["hl"], "en");
        assert_eq!(en_ctx["client"]["gl"], "US");

        let pt_ctx = base_context_for_lang("pt");
        assert_eq!(pt_ctx["client"]["hl"], "pt");
        assert_eq!(pt_ctx["client"]["gl"], "BR");

        let pt_br_ctx = base_context_for_lang("  PT-BR  ");
        assert_eq!(pt_br_ctx["client"]["hl"], "pt");
        assert_eq!(pt_br_ctx["client"]["gl"], "BR");

        let unknown_ctx = base_context_for_lang("fr");
        assert_eq!(unknown_ctx["client"]["hl"], "en");
        assert_eq!(unknown_ctx["client"]["gl"], "US");

        let empty_ctx = base_context_for_lang("");
        assert_eq!(empty_ctx["client"]["hl"], "en");
        assert_eq!(empty_ctx["client"]["gl"], "US");

        // Verify global language toggle updates InnertubeClient::base_context() and restores default "en"
        assert_eq!(current_innertube_language(), "en");
        assert_eq!(InnertubeClient::base_context()["client"]["hl"], "en");
        assert_eq!(InnertubeClient::base_context()["client"]["gl"], "US");

        set_innertube_language("pt-BR");
        assert_eq!(current_innertube_language(), "pt");
        assert_eq!(InnertubeClient::base_context()["client"]["hl"], "pt");
        assert_eq!(InnertubeClient::base_context()["client"]["gl"], "BR");

        set_innertube_language("en");
        assert_eq!(current_innertube_language(), "en");
        assert_eq!(InnertubeClient::base_context()["client"]["hl"], "en");
        assert_eq!(InnertubeClient::base_context()["client"]["gl"], "US");
    }

    #[test]
    fn test_is_non_artist_metadata_token_filters_play_counts_and_keeps_real_artists() {
        let non_artist_tokens = [
            "",
            "   ",
            "•",
            "-",
            "–",
            "—",
            "&",
            ",",
            "|",
            "/",
            "3:20",
            "1:02:03",
            "125 mi de reproduções",
            "Reproduzida 125 mi de vezes",
            "Tocada 125 mi de vezes",
            "Played 125M times",
            "125M plays",
            "125M views",
            "450M views",
            "125 mi de visualizações",
            "115 mi de ouvintes mensais",
            "115M monthly listeners",
            "52.3M monthly audience",
            "12 mi de inscritos",
            "12M subscribers",
            "25 songs",
            "12 músicas",
            "125M",
            "1,2 mi",
            "450 mil",
            "10K+",
            "2024",
            "1999",
            "Artista",
            "Artist",
            "Álbum",
            "Album",
            "Música",
            "Song",
            "Single",
            "EP",
            "Playlist",
            "Podcast",
            "Episódio",
            "Episode",
            "Live",
            "Ao vivo",
            "Explicit",
            "YouTube Music",
            "Rádio Automática",
        ];

        for token in non_artist_tokens {
            assert!(
                is_non_artist_metadata_token(token),
                "Expected metadata token to be rejected: {token:?}"
            );
        }

        let real_artists = [
            "Coldplay",
            "Playboi Carti",
            "Radiohead",
            "21 Savage",
            "50 Cent",
            "30 Seconds to Mars",
            "Blink-182",
            "100 gecs",
            "3 Doors Down",
            "Sum 41",
            "Maroon 5",
            "The Weeknd",
            "Tyler, The Creator",
            "2AM",
            "Linkin Park",
        ];

        for artist in real_artists {
            assert!(
                !is_non_artist_metadata_token(artist),
                "Expected real artist NOT to be filtered out: {artist:?}"
            );
        }
    }

    #[test]
    fn test_parse_responsive_list_item_prefers_artist_endpoint_and_ignores_play_counts() {
        // Row with PT type badge + PT play count before the verified Artist endpoint run
        let row_with_verified_artist = json!({
            "playlistItemData": { "videoId": "4NRXx6U8ABQ" },
            "flexColumns": [
                {
                    "musicResponsiveListItemFlexColumnRenderer": {
                        "text": { "runs": [{ "text": "Blinding Lights" }] }
                    }
                },
                {
                    "musicResponsiveListItemFlexColumnRenderer": {
                        "text": {
                            "runs": [
                                { "text": "Música" },
                                { "text": " • " },
                                { "text": "Reproduzida 125 mi de vezes" },
                                { "text": " • " },
                                {
                                    "text": "The Weeknd",
                                    "navigationEndpoint": {
                                        "browseEndpoint": {
                                            "browseId": "UC0WP5P-ufpRfjbNrmOWwLBQ",
                                            "browseEndpointContextSupportedConfigs": {
                                                "browseEndpointContextMusicConfig": {
                                                    "pageType": "MUSIC_PAGE_TYPE_ARTIST"
                                                }
                                            }
                                        }
                                    }
                                },
                                { "text": " • " },
                                { "text": "3:20" }
                            ]
                        }
                    }
                }
            ]
        });

        let parsed = parse_responsive_list_item_track(&row_with_verified_artist)
            .expect("track with verified artist endpoint should parse");
        assert_eq!(parsed.title, "Blinding Lights");
        assert_eq!(parsed.artist, "The Weeknd");
        assert_eq!(parsed.album, "");
        assert_eq!(parsed.duration_text, "3:20");

        // Row with multiple verified artists, verified album, and play count
        let multi_artist_row = json!({
            "playlistItemData": { "videoId": "34Na4j8AVgA" },
            "flexColumns": [
                {
                    "musicResponsiveListItemFlexColumnRenderer": {
                        "text": { "runs": [{ "text": "Starboy" }] }
                    }
                },
                {
                    "musicResponsiveListItemFlexColumnRenderer": {
                        "text": {
                            "runs": [
                                {
                                    "text": "The Weeknd",
                                    "navigationEndpoint": {
                                        "browseEndpoint": {
                                            "browseId": "UC0WP5P-ufpRfjbNrmOWwLBQ",
                                            "browseEndpointContextSupportedConfigs": {
                                                "browseEndpointContextMusicConfig": {
                                                    "pageType": "MUSIC_PAGE_TYPE_ARTIST"
                                                }
                                            }
                                        }
                                    }
                                },
                                { "text": " & " },
                                {
                                    "text": "Daft Punk",
                                    "navigationEndpoint": {
                                        "browseEndpoint": {
                                            "browseId": "UC_kRDKYrUlrbtrSiyu5Tflg"
                                        }
                                    }
                                },
                                { "text": " • " },
                                {
                                    "text": "Starboy",
                                    "navigationEndpoint": {
                                        "browseEndpoint": {
                                            "browseId": "MPREb_starboy123",
                                            "browseEndpointContextSupportedConfigs": {
                                                "browseEndpointContextMusicConfig": {
                                                    "pageType": "MUSIC_PAGE_TYPE_ALBUM"
                                                }
                                            }
                                        }
                                    }
                                },
                                { "text": " • " },
                                { "text": "1.2B plays" },
                                { "text": " • " },
                                { "text": "3:50" }
                            ]
                        }
                    }
                }
            ]
        });

        let parsed_multi = parse_responsive_list_item_track(&multi_artist_row)
            .expect("multi-artist row should parse");
        assert_eq!(parsed_multi.artist, "The Weeknd, Daft Punk");
        assert_eq!(parsed_multi.album, "Starboy");
        assert_eq!(parsed_multi.duration_text, "3:50");

        // Row with ONLY a play count + duration must NOT set artist or album to the play count
        let play_count_only_row = json!({
            "playlistItemData": { "videoId": "vidPlayOnly1" },
            "flexColumns": [
                {
                    "musicResponsiveListItemFlexColumnRenderer": {
                        "text": { "runs": [{ "text": "Save Your Tears" }] }
                    }
                },
                {
                    "musicResponsiveListItemFlexColumnRenderer": {
                        "text": {
                            "runs": [
                                { "text": "125 mi de reproduções" },
                                { "text": " • " },
                                { "text": "3:20" }
                            ]
                        }
                    }
                }
            ]
        });

        let parsed_only = parse_responsive_list_item_track(&play_count_only_row)
            .expect("row with play count only should still parse as a track");
        assert_eq!(parsed_only.artist, "YouTube Music");
        assert_eq!(parsed_only.album, "");
        assert_eq!(parsed_only.duration_text, "3:20");
    }

    #[test]
    fn test_artist_row_with_menu_video_id_is_not_parsed_as_track() {
        let artist_row = json!({
            "navigationEndpoint": {
                "browseEndpoint": {
                    "browseId": "UC0WP5P-ufpRfjbNrmOWwLBQ",
                    "browseEndpointContextSupportedConfigs": {
                        "browseEndpointContextMusicConfig": {
                            "pageType": "MUSIC_PAGE_TYPE_ARTIST"
                        }
                    }
                }
            },
            "flexColumns": [
                {
                    "musicResponsiveListItemFlexColumnRenderer": {
                        "text": { "runs": [{ "text": "The Weeknd" }] }
                    }
                },
                {
                    "musicResponsiveListItemFlexColumnRenderer": {
                        "text": {
                            "runs": [
                                { "text": "Artista" },
                                { "text": " • " },
                                { "text": "115 mi de ouvintes mensais" }
                            ]
                        }
                    }
                }
            ],
            "menu": {
                "menuRenderer": {
                    "items": [
                        {
                            "menuNavigationItemRenderer": {
                                "text": { "runs": [{ "text": "Start radio" }] },
                                "navigationEndpoint": {
                                    "watchPlaylistEndpoint": {
                                        "playlistId": "RDEM_weeknd",
                                        "videoId": "menuLeakVid1"
                                    }
                                }
                            }
                        }
                    ]
                }
            }
        });

        assert!(
            parse_responsive_list_item_track(&artist_row).is_none(),
            "Artist row with only a menu videoId must not be parsed as a track"
        );

        // Non-track two-row card (Album/Artist) with menu videoId and no watchEndpoint must also return None
        let album_two_row = json!({
            "navigationEndpoint": {
                "browseEndpoint": {
                    "browseId": "MPREb_afterhours",
                    "browseEndpointContextSupportedConfigs": {
                        "browseEndpointContextMusicConfig": {
                            "pageType": "MUSIC_PAGE_TYPE_ALBUM"
                        }
                    }
                }
            },
            "title": { "runs": [{ "text": "After Hours" }] },
            "subtitle": { "runs": [{ "text": "Album" }, { "text": " • " }, { "text": "The Weeknd" }] },
            "menu": {
                "menuRenderer": {
                    "items": [{ "watchEndpoint": { "videoId": "menuLeakVid2" } }]
                }
            }
        });
        assert!(
            try_parse_two_row_track(&album_two_row).is_none(),
            "Album two-row card with only a menu videoId must not be parsed as a track"
        );
    }

    #[test]
    fn test_music_card_shelf_artist_context_propagates_to_top_songs_without_artist_column() {
        let search_response = json!({
            "contents": {
                "sectionListRenderer": {
                    "contents": [
                        {
                            "musicCardShelfRenderer": {
                                "title": {
                                    "runs": [
                                        {
                                            "text": "Linkin Park",
                                            "navigationEndpoint": {
                                                "browseEndpoint": {
                                                    "browseId": "UCZU9T1ceaOgwfLRq7OKFU4Q",
                                                    "browseEndpointContextSupportedConfigs": {
                                                        "browseEndpointContextMusicConfig": {
                                                            "pageType": "MUSIC_PAGE_TYPE_ARTIST"
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    ]
                                },
                                "subtitle": {
                                    "runs": [
                                        { "text": "Artista" },
                                        { "text": " • " },
                                        { "text": "52 mi de ouvintes mensais" }
                                    ]
                                },
                                "buttons": [
                                    {
                                        "buttonRenderer": {
                                            "command": {
                                                "watchEndpoint": { "videoId": "shuffleBtnVid" }
                                            }
                                        }
                                    }
                                ],
                                "contents": [
                                    {
                                        "musicResponsiveListItemRenderer": {
                                            "playlistItemData": { "videoId": "kXYiU_JCYtU" },
                                            "flexColumns": [
                                                {
                                                    "musicResponsiveListItemFlexColumnRenderer": {
                                                        "text": { "runs": [{ "text": "Numb" }] }
                                                    }
                                                },
                                                {
                                                    "musicResponsiveListItemFlexColumnRenderer": {
                                                        "text": {
                                                            "runs": [
                                                                { "text": "Reproduzida 125 mi de vezes" }
                                                            ]
                                                        }
                                                    }
                                                }
                                            ]
                                        }
                                    }
                                ]
                            }
                        }
                    ]
                }
            }
        });

        let mut tracks = Vec::new();
        collect_tracks_recursive(&search_response, &mut tracks);

        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0].video_id, "kXYiU_JCYtU");
        assert_eq!(tracks[0].title, "Numb");
        assert_eq!(tracks[0].artist, "Linkin Park");
        assert_eq!(tracks[0].album, "");
    }
}
