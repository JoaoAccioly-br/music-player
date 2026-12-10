import { defineStore } from 'pinia'
import { computed, ref, shallowRef, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { translate, type AppLanguage } from '../i18n'

export type { AppLanguage }

export type RepeatMode = 'off' | 'all' | 'one'
export type ThemeMode = 'dark' | 'light'
export type RightPanelTab = 'queue' | 'lyrics' | 'related'
export type SearchFilter = 'all' | 'songs' | 'videos' | 'albums' | 'artists' | 'playlists'
export type StatsPeriod = 'today' | 'week' | 'month' | 'all'
export type ToastType = 'success' | 'info' | 'warning'

export interface TrackItem {
  video_id: string
  title: string
  artist: string
  album: string
  duration_text: string
  duration_secs: number
  thumbnail_url: string
}

export interface PlaylistItem {
  playlist_id: string
  title: string
  subtitle: string
  track_count_text: string
  thumbnail_url: string
}

export interface LocalPlaylist {
  id: string
  title: string
  tracks: TrackItem[]
  created_at_unix: number
}

export interface HomeSection {
  title: string
  items: TrackItem[]
}

export interface AuthStatus {
  is_authenticated: boolean
  sapisid_preview: string
  account_hint: string
  auth_method: string
  has_sapisid: boolean
  updated_at: number
}

export interface TimedLyricLine {
  timeSecs: number | null
  text: string
}

export interface LyricsData {
  videoId: string
  hasLyrics: boolean
  isSynced: boolean
  lines: string[]
  timedLines: TimedLyricLine[]
  sourceLabel: string
}

export interface TopTrackStat {
  track: TrackItem
  play_count: number
  total_listened_secs: number
  last_played_at: number
}

export interface TopArtistStat {
  artist: string
  play_count: number
  total_listened_secs: number
  sample_thumbnail_url: string
}

export interface RecentTrackItem {
  track: TrackItem
  played_at_unix: number
  listened_secs: number
}

export interface ListeningStats {
  period: string
  total_plays: number
  total_listened_secs: number
  unique_tracks: number
  unique_artists: number
  top_tracks: TopTrackStat[]
  top_artists: TopArtistStat[]
  recent_tracks: RecentTrackItem[]
}

export interface ToastItem {
  id: number
  message: string
  type: ToastType
}

export interface ContextMenuState {
  open: boolean
  track: TrackItem | null
  x: number
  y: number
}

export interface PlaylistModalState {
  open: boolean
  pendingTrack: TrackItem | null
}

interface RawTimedLyricLine {
  time_secs?: number | null
  timeSecs?: number | null
  text?: string
}

interface RawLyricsResponse {
  video_id?: string
  videoId?: string
  has_lyrics?: boolean
  hasLyrics?: boolean
  is_synced?: boolean
  isSynced?: boolean
  lines?: string[]
  timed_lines?: RawTimedLyricLine[]
  timedLines?: RawTimedLyricLine[]
  source_label?: string
  sourceLabel?: string
}

export interface RustPlayerState {
  is_playing: boolean
  current_track_title: string
  current_track_artist: string
  current_thumbnail_url: string
  volume: number
  queue_index: number
  queue_len: number
  video_id: string
  position_secs: number
  duration_secs: number
  is_loading: boolean
  audio_quality_label: string
  buffer_size_mb: number
  repeat_mode: RepeatMode
  autoplay_radio: boolean
  low_ram_no_images: boolean
  error_message: string | null
  queue_source_label: string
  sleep_timer_remaining_secs: number | null
  theme: string
  language: string
}

export const PASTEL_GRADIENTS = [
  'from-[#FAD0C4] via-[#FFD1FF] to-[#FBC2EB]',
  'from-[#B9F3E4] via-[#C9E4DE] to-[#A8E6CF]',
  'from-[#D9C2FF] via-[#B8C0FF] to-[#E2C2FF]',
  'from-[#FDEBC8] via-[#E8F3D6] to-[#D9EDBF]',
  'from-[#C2D9FF] via-[#D4C7FF] to-[#E2C2FF]',
] as const

export function getPastelGradient(seed: string | number): string {
  if (typeof seed === 'number') {
    return PASTEL_GRADIENTS[Math.abs(seed) % PASTEL_GRADIENTS.length]
  }
  let hash = 0
  for (let i = 0; i < seed.length; i++) {
    hash = (hash * 31 + seed.charCodeAt(i)) | 0
  }
  return PASTEL_GRADIENTS[Math.abs(hash) % PASTEL_GRADIENTS.length]
}

export function formatTime(seconds: number): string {
  if (!Number.isFinite(seconds) || seconds < 0) return '0:00'
  const totalSecs = Math.floor(seconds)
  const mins = Math.floor(totalSecs / 60)
  const secs = totalSecs % 60
  return `${mins}:${secs.toString().padStart(2, '0')}`
}

export function computeActiveLyricIndex(
  lyrics: LyricsData | null,
  positionSecs: number,
  durationSecs: number
): number {
  const timed = lyrics?.timedLines ?? []
  if (!timed.length) return -1

  if (lyrics?.isSynced) {
    // Small lookahead (0.2s) compensates for ticker/IPC latency so verses highlight on beat
    const adjustedPos = Math.max(0, positionSecs) + 0.2
    let activeIdx = -1
    for (let i = 0; i < timed.length; i++) {
      const ts = timed[i].timeSecs
      if (ts !== null && ts <= adjustedPos) {
        activeIdx = i
      } else if (ts !== null && ts > adjustedPos) {
        break
      }
    }
    return activeIdx
  }

  const dur = Math.max(1, durationSecs || 200)
  const ratio = Math.min(0.99, Math.max(0, positionSecs / dur))
  return Math.floor(ratio * timed.length)
}

export function getLyricLineSeekSecs(
  lyrics: LyricsData | null,
  lineIdx: number,
  durationSecs: number
): number {
  const timed = lyrics?.timedLines ?? []
  if (!timed.length || lineIdx < 0 || lineIdx >= timed.length) return 0
  const ts = timed[lineIdx].timeSecs
  if (lyrics?.isSynced && ts !== null) {
    return Math.max(0, ts)
  }
  const dur = Math.max(1, durationSecs || 200)
  return (lineIdx / timed.length) * dur
}

function readStoredValue(key: string): string | null {
  if (typeof window === 'undefined') return null
  try {
    return localStorage.getItem(key)
  } catch {
    return null
  }
}

function writeStoredValue(key: string, value: string) {
  if (typeof window === 'undefined') return
  try {
    localStorage.setItem(key, value)
  } catch {
    // Ignore storage errors
  }
}

export const usePlayerStore = defineStore('player', () => {
  // Theme state with localStorage + Rust persistence
  const savedTheme = readStoredValue('ytm-theme') as ThemeMode | null
  const theme = ref<ThemeMode>(savedTheme === 'light' || savedTheme === 'dark' ? savedTheme : 'dark')

  // Language state defaulting to English ('en')
  const savedLanguage = readStoredValue('ytm-language')
  const language = ref<AppLanguage>(
    savedLanguage === 'en' || savedLanguage === 'pt' ? savedLanguage : 'en'
  )

  function applyThemeToDom(mode: ThemeMode) {
    if (typeof document === 'undefined') return
    const root = document.documentElement
    root.setAttribute('data-theme', mode)
    if (mode === 'dark') {
      root.classList.add('dark')
      root.classList.remove('light')
    } else {
      root.classList.add('light')
      root.classList.remove('dark')
    }
    writeStoredValue('ytm-theme', mode)
  }

  applyThemeToDom(theme.value)

  // Core Player State (starts completely empty — ZERO mocked tracks)
  const isPlaying = ref(false)
  const currentTrackTitle = ref('')
  const currentTrackArtist = ref('')
  const currentThumbnailUrl = ref('')
  const volume = ref(0.8)
  const queueIndex = ref(0)
  const queueLen = ref(0)
  const videoId = ref('')
  const positionSecs = ref(0)
  const durationSecs = ref(0)
  const isLoading = ref(false)
  const audioQualityLabel = ref('')
  const bufferSizeMb = ref(0)
  const repeatMode = ref<RepeatMode>('off')
  const autoplayRadio = ref(true)
  const lowRamNoImages = ref(false)
  const errorMessage = ref<string | null>(null)
  const queueSourceLabel = ref('')
  const sleepTimerRemainingSecs = ref<number | null>(null)
  const isTauriConnected = ref(false)
  const lastSyncTimestamp = ref<string>('')

  // Right Panel, Fullscreen & Search Filter State
  const queue = shallowRef<TrackItem[]>([])
  const rightPanelOpen = ref(false)
  const rightPanelTab = ref<RightPanelTab>('queue')
  const isFullscreenPlayer = ref(false)
  const searchFilter = ref<SearchFilter>('all')

  // Keep isQueueDrawerOpen synced for compatibility
  const isQueueDrawerOpen = computed({
    get: () => rightPanelOpen.value,
    set: (val: boolean) => {
      rightPanelOpen.value = val
    },
  })

  // Lyrics & Related Tracks State
  const lyrics = ref<LyricsData | null>(null)
  const isLoadingLyrics = ref(false)
  const relatedTracks = shallowRef<TrackItem[]>([])
  const isLoadingRelated = ref(false)
  let relatedTracksForVideoId = ''

  // UI Overlays & Cross-View Actions
  const toasts = ref<ToastItem[]>([])
  const contextMenu = ref<ContextMenuState>({ open: false, track: null, x: 0, y: 0 })
  const playlistModal = ref<PlaylistModalState>({ open: false, pendingTrack: null })
  const pendingArtistSearch = ref<string | null>(null)

  // Listening Stats & Local Playlists State
  const listeningStats = ref<ListeningStats | null>(null)
  const statsPeriod = ref<StatsPeriod>('week')
  const isLoadingStats = ref(false)
  const isClearingStats = ref(false)
  const recentTracks = shallowRef<TrackItem[]>([])
  const localPlaylists = ref<LocalPlaylist[]>([])

  const currentTrackAlbum = computed(() => queue.value[queueIndex.value]?.album?.trim() || '')

  // Auth & Innertube Catalog State
  const authStatus = ref<AuthStatus>({
    is_authenticated: false,
    sapisid_preview: '',
    account_hint: '',
    auth_method: '',
    has_sapisid: false,
    updated_at: 0,
  })
  const authError = ref<string | null>(null)
  const homeSections = shallowRef<HomeSection[]>([])
  const exploreResults = shallowRef<TrackItem[]>([])
  const searchResults = shallowRef<TrackItem[]>([])
  const likedTracks = shallowRef<TrackItem[]>([])
  const userPlaylists = shallowRef<PlaylistItem[]>([])
  const selectedPlaylistId = ref<string>('')
  const selectedPlaylistTracks = shallowRef<TrackItem[]>([])
  const selectedPlaylistTitle = ref<string>('')
  const activeContentRequests = ref(0)
  const isFetchingContent = computed(() => activeContentRequests.value > 0)

  let unlistenPlayerFn: UnlistenFn | null = null
  let unlistenAuthFn: UnlistenFn | null = null
  let unlistenQueueFn: UnlistenFn | null = null
  let unlistenLikedFn: UnlistenFn | null = null
  let initPromise: Promise<void> | null = null

  let toastSeq = 0
  const toastTimers = new Map<number, ReturnType<typeof setTimeout>>()

  function showToast(message: string, type: ToastType = 'success') {
    const trimmed = message.trim()
    if (!trimmed) return
    const id = ++toastSeq
    const next = [...toasts.value, { id, message: trimmed, type }]
    while (next.length > 3) {
      const removed = next.shift()
      if (removed) {
        const existingTimer = toastTimers.get(removed.id)
        if (existingTimer) {
          clearTimeout(existingTimer)
          toastTimers.delete(removed.id)
        }
      }
    }
    toasts.value = next
    const timer = setTimeout(() => {
      dismissToast(id)
    }, 2800)
    toastTimers.set(id, timer)
  }

  function dismissToast(id: number) {
    const timer = toastTimers.get(id)
    if (timer) {
      clearTimeout(timer)
      toastTimers.delete(id)
    }
    toasts.value = toasts.value.filter((t) => t.id !== id)
  }

  function openContextMenu(track: TrackItem, x: number, y: number) {
    contextMenu.value = { open: true, track, x, y }
  }

  function closeContextMenu() {
    if (!contextMenu.value.open && !contextMenu.value.track) return
    contextMenu.value = { open: false, track: null, x: 0, y: 0 }
  }

  function openPlaylistModal(pendingTrack?: TrackItem | null) {
    playlistModal.value = { open: true, pendingTrack: pendingTrack ?? null }
  }

  function closePlaylistModal() {
    playlistModal.value = { open: false, pendingTrack: null }
  }

  function requestArtistSearch(artistName: string) {
    const trimmed = artistName.trim()
    if (!trimmed) return
    if (pendingArtistSearch.value === trimmed) {
      pendingArtistSearch.value = null
      queueMicrotask(() => {
        pendingArtistSearch.value = trimmed
      })
    } else {
      pendingArtistSearch.value = trimmed
    }
  }

  function applyRustState(state: RustPlayerState) {
    const previousVideoId = videoId.value
    isPlaying.value = state.is_playing
    currentTrackTitle.value = state.current_track_title
    currentTrackArtist.value = state.current_track_artist
    currentThumbnailUrl.value =
      state.current_thumbnail_url ||
      (state.video_id ? `https://i.ytimg.com/vi/${state.video_id}/hqdefault.jpg` : '')
    volume.value = state.volume
    queueIndex.value = state.queue_index
    queueLen.value = state.queue_len ?? queue.value.length
    videoId.value = state.video_id
    positionSecs.value = state.position_secs
    durationSecs.value = state.duration_secs
    isLoading.value = state.is_loading
    audioQualityLabel.value = state.audio_quality_label
    bufferSizeMb.value = state.buffer_size_mb
    repeatMode.value = state.repeat_mode ?? 'off'
    autoplayRadio.value = state.autoplay_radio ?? true
    lowRamNoImages.value = state.low_ram_no_images ?? false
    errorMessage.value = state.error_message
    queueSourceLabel.value = state.queue_source_label ?? ''
    sleepTimerRemainingSecs.value = state.sleep_timer_remaining_secs ?? null

    if (state.theme === 'light' || state.theme === 'dark') {
      if (theme.value !== state.theme) {
        theme.value = state.theme
      }
      applyThemeToDom(state.theme)
    }

    if (state.language === 'en' || state.language === 'pt') {
      if (language.value !== state.language) {
        language.value = state.language
      }
      writeStoredValue('ytm-language', state.language)
    }

    if (state.video_id && state.video_id !== previousVideoId) {
      if (rightPanelTab.value !== 'lyrics' && !isFullscreenPlayer.value) {
        lyrics.value = null
      }
    } else if (!state.video_id) {
      lyrics.value = null
      relatedTracks.value = []
      relatedTracksForVideoId = ''
    }
  }

  async function setTheme(mode: ThemeMode) {
    theme.value = mode
    applyThemeToDom(mode)
    if (isTauriConnected.value) {
      try {
        const state = await invoke<RustPlayerState>('set_theme', { theme: mode })
        applyRustState(state)
      } catch (err) {
        errorMessage.value = String(err)
      }
    }
  }

  async function toggleTheme() {
    await setTheme(theme.value === 'dark' ? 'light' : 'dark')
  }

  async function setLanguage(lang: AppLanguage) {
    const normalized: AppLanguage = lang === 'pt' ? 'pt' : 'en'
    language.value = normalized
    writeStoredValue('ytm-language', normalized)
    if (isTauriConnected.value) {
      try {
        const state = await invoke<RustPlayerState>('set_language', { language: normalized })
        applyRustState(state)
      } catch (err) {
        errorMessage.value = String(err)
      }
    }
  }

  async function toggleLanguage() {
    await setLanguage(language.value === 'en' ? 'pt' : 'en')
  }

  async function setSleepTimer(minutes: number | null) {
    const normalized = minutes && minutes > 0 ? Math.floor(minutes) : null
    if (isTauriConnected.value) {
      try {
        const state = await invoke<RustPlayerState>('set_sleep_timer', { minutes: normalized })
        applyRustState(state)
      } catch (err) {
        errorMessage.value = String(err)
        return
      }
    } else {
      sleepTimerRemainingSecs.value = normalized ? normalized * 60 : null
    }

    if (normalized) {
      showToast(translate(language.value, 'toast.sleepTimerSet', { mins: normalized }), 'info')
    } else {
      showToast(translate(language.value, 'toast.sleepTimerCancelled'), 'info')
    }
  }

  function initStore(): Promise<void> {
    if (initPromise) return initPromise
    initPromise = (async () => {
      applyThemeToDom(theme.value)

      // Register listeners BEFORE fetching initial snapshots so events arriving
      // during bootstrap/WebView reopen are never missed.
      try {
        if (!unlistenPlayerFn) {
          unlistenPlayerFn = await listen<RustPlayerState>('player-state-changed', (event) => {
            applyRustState(event.payload)
          })
        }

        if (!unlistenQueueFn) {
          unlistenQueueFn = await listen<TrackItem[]>('queue-changed', (event) => {
            queue.value = event.payload
            queueLen.value = event.payload.length
          })
        }

        if (!unlistenLikedFn) {
          unlistenLikedFn = await listen<TrackItem[]>('liked-tracks-changed', (event) => {
            if (Array.isArray(event.payload)) {
              likedTracks.value = event.payload
            }
          })
        }

        if (!unlistenAuthFn) {
          unlistenAuthFn = await listen<AuthStatus>('auth-state-changed', (event) => {
            authStatus.value = event.payload
            authError.value = null
            loadHomeFeed()
            loadLikedMusic()
            loadUserPlaylists()
          })
        }

        const state = await invoke<RustPlayerState>('get_player_state')
        applyRustState(state)
        isTauriConnected.value = true
      } catch {
        // Browser preview fallback outside Tauri runtime (zero mock tracks)
        cleanupStore()
        isTauriConnected.value = false
        lastSyncTimestamp.value = new Date().toLocaleTimeString()
        return
      }

      // Secondary bootstrap calls — errors here must NOT downgrade isTauriConnected
      try {
        const status = await invoke<AuthStatus>('get_auth_status')
        authStatus.value = status
      } catch (err) {
        errorMessage.value = String(err)
      }

      await fetchQueue()
      await Promise.all([
        loadHomeFeed(),
        loadLikedMusic(),
        loadUserPlaylists(),
        loadListeningStats('week'),
      ])
    })().finally(() => {
      initPromise = null
    })

    return initPromise
  }

  async function fetchQueue() {
    if (!isTauriConnected.value) return
    try {
      const items = await invoke<TrackItem[]>('get_queue')
      if (Array.isArray(items)) {
        queue.value = items
        queueLen.value = items.length
      }
    } catch (err) {
      errorMessage.value = String(err)
    }
  }

  let latestLyricsRequestId = 0
  async function fetchLyrics(
    forceVideoId?: string,
    forceTitle?: string,
    forceArtist?: string,
    force = false
  ) {
    const targetVideoId = (forceVideoId ?? videoId.value).trim()
    const targetTitle = (forceTitle ?? currentTrackTitle.value).trim()
    const targetArtist = (forceArtist ?? currentTrackArtist.value).trim()
    if (!targetVideoId && !targetTitle) return

    if (
      !force &&
      targetVideoId &&
      lyrics.value?.videoId === targetVideoId &&
      !isLoadingLyrics.value
    ) {
      return
    }

    const requestId = ++latestLyricsRequestId
    isLoadingLyrics.value = true
    try {
      if (isTauriConnected.value) {
        const raw = await invoke<RawLyricsResponse>('get_track_lyrics', {
          videoId: targetVideoId,
          title: targetTitle || null,
          artist: targetArtist || null,
        })
        if (requestId !== latestLyricsRequestId) return
        if (targetVideoId && videoId.value && videoId.value !== targetVideoId) return

        const rawTimed = Array.isArray(raw.timedLines)
          ? raw.timedLines
          : Array.isArray(raw.timed_lines)
            ? raw.timed_lines
            : []
        const resolvedLines = Array.isArray(raw.lines) && raw.lines.length > 0 ? raw.lines : []

        let timedLines: TimedLyricLine[] = rawTimed
          .filter((item) => typeof item?.text === 'string' && item.text.trim().length > 0)
          .map((item) => {
            const ts = item.timeSecs ?? item.time_secs
            return {
              timeSecs: typeof ts === 'number' && Number.isFinite(ts) ? ts : null,
              text: item.text!.trim(),
            }
          })

        if (timedLines.length === 0 && resolvedLines.length > 0) {
          timedLines = resolvedLines.map((text) => ({ timeSecs: null, text }))
        }

        const hasLyrics = Boolean(raw.hasLyrics ?? raw.has_lyrics) && timedLines.length > 0
        const isSynced =
          hasLyrics &&
          Boolean(raw.isSynced ?? raw.is_synced) &&
          timedLines.some((line) => line.timeSecs !== null)

        lyrics.value = {
          videoId: raw.videoId ?? raw.video_id ?? targetVideoId,
          hasLyrics,
          isSynced,
          lines: hasLyrics ? timedLines.map((l) => l.text) : [],
          timedLines: hasLyrics ? timedLines : [],
          sourceLabel:
            raw.sourceLabel ??
            raw.source_label ??
            (hasLyrics
              ? isSynced
                ? translate(language.value, 'lyrics.syncedBadge')
                : translate(language.value, 'lyrics.estimatedBadge')
              : translate(language.value, 'lyrics.unavailable')),
        }
      } else {
        if (requestId !== latestLyricsRequestId) return
        lyrics.value = {
          videoId: targetVideoId,
          hasLyrics: false,
          isSynced: false,
          lines: [],
          timedLines: [],
          sourceLabel: translate(language.value, 'lyrics.unavailable'),
        }
      }
    } catch {
      if (requestId !== latestLyricsRequestId) return
      if (targetVideoId && videoId.value && videoId.value !== targetVideoId) return

      lyrics.value = {
        videoId: targetVideoId,
        hasLyrics: false,
        isSynced: false,
        lines: [],
        timedLines: [],
        sourceLabel: translate(language.value, 'lyrics.unavailable'),
      }
    } finally {
      if (requestId === latestLyricsRequestId) {
        isLoadingLyrics.value = false
      }
    }
  }

  let latestRelatedRequestId = 0
  async function refreshRelatedTracks(targetVideoId?: string, force = false) {
    const vid = (targetVideoId ?? videoId.value).trim()
    if (!vid) {
      latestRelatedRequestId += 1
      relatedTracks.value = []
      relatedTracksForVideoId = ''
      isLoadingRelated.value = false
      return
    }

    if (!force && relatedTracksForVideoId === vid && relatedTracks.value.length > 0) {
      return
    }

    if (!isTauriConnected.value) {
      relatedTracks.value = []
      relatedTracksForVideoId = ''
      isLoadingRelated.value = false
      return
    }

    const requestId = ++latestRelatedRequestId
    isLoadingRelated.value = true
    try {
      const items = await invoke<TrackItem[]>('get_related_tracks', { videoId: vid })
      if (requestId !== latestRelatedRequestId) return
      if (!targetVideoId && videoId.value && videoId.value !== vid) return
      relatedTracks.value = Array.isArray(items) ? items : []
      relatedTracksForVideoId = vid
    } catch {
      if (requestId !== latestRelatedRequestId) return
      relatedTracks.value = []
      relatedTracksForVideoId = ''
    } finally {
      if (requestId === latestRelatedRequestId) {
        isLoadingRelated.value = false
      }
    }
  }

  let latestRecentRequestId = 0
  async function refreshRecentTracks() {
    if (!isTauriConnected.value) return
    const requestId = ++latestRecentRequestId
    try {
      const stats = await invoke<ListeningStats>('get_listening_stats', { period: 'all' })
      if (requestId !== latestRecentRequestId) return
      if (stats && Array.isArray(stats.recent_tracks)) {
        recentTracks.value = stats.recent_tracks.map((r) => r.track)
      }
    } catch {
      // Non-fatal background refresh
    }
  }

  watch(videoId, (newVid) => {
    if (!newVid) {
      lyrics.value = null
      relatedTracks.value = []
      relatedTracksForVideoId = ''
      return
    }
    if (rightPanelTab.value === 'lyrics' || isFullscreenPlayer.value) {
      fetchLyrics(newVid, currentTrackTitle.value, currentTrackArtist.value)
    }
    if ((rightPanelOpen.value && rightPanelTab.value === 'related') || isFullscreenPlayer.value) {
      refreshRelatedTracks(newVid, true)
    } else {
      relatedTracks.value = []
      relatedTracksForVideoId = ''
    }
    refreshRecentTracks()
  })

  async function playQueueIndex(index: number) {
    if (isTauriConnected.value) {
      try {
        const state = await invoke<RustPlayerState>('play_queue_index', { index })
        applyRustState(state)
      } catch (err) {
        errorMessage.value = String(err)
      }
    } else {
      const chosen = queue.value[index]
      if (!chosen) return
      queueIndex.value = index
      videoId.value = chosen.video_id
      currentTrackTitle.value = chosen.title
      currentTrackArtist.value = chosen.artist
      currentThumbnailUrl.value = chosen.thumbnail_url
      positionSecs.value = 0
      durationSecs.value = chosen.duration_secs || 0
      isPlaying.value = true
    }
  }

  async function removeFromQueue(index: number) {
    if (isTauriConnected.value) {
      try {
        const updated = await invoke<TrackItem[]>('remove_from_queue', { index })
        queue.value = updated
        queueLen.value = updated.length
      } catch (err) {
        errorMessage.value = String(err)
      }
    } else if (index >= 0 && index < queue.value.length) {
      const newQ = [...queue.value]
      newQ.splice(index, 1)
      queue.value = newQ
      if (newQ.length === 0) {
        queueIndex.value = 0
        queueLen.value = 0
        videoId.value = ''
        currentTrackTitle.value = ''
        currentTrackArtist.value = ''
        currentThumbnailUrl.value = ''
        isPlaying.value = false
        queueSourceLabel.value = ''
      } else {
        if (index < queueIndex.value) {
          queueIndex.value = Math.max(0, queueIndex.value - 1)
        } else if (queueIndex.value >= newQ.length) {
          queueIndex.value = newQ.length - 1
        }
        queueLen.value = newQ.length
      }
    }
  }

  async function clearQueue() {
    if (isTauriConnected.value) {
      try {
        const updated = await invoke<TrackItem[]>('clear_queue')
        queue.value = updated
        queueLen.value = updated.length
      } catch (err) {
        errorMessage.value = String(err)
      }
    } else {
      const current = queue.value[queueIndex.value]
      if (current) {
        queue.value = [current]
        queueIndex.value = 0
        queueLen.value = 1
      } else {
        queue.value = []
        queueIndex.value = 0
        queueLen.value = 0
      }
    }
  }

  async function shuffleQueue() {
    if (isTauriConnected.value) {
      try {
        const updated = await invoke<TrackItem[]>('shuffle_queue')
        queue.value = updated
        queueLen.value = updated.length
      } catch (err) {
        errorMessage.value = String(err)
      }
    } else if (queue.value.length > 1) {
      const current = queue.value[queueIndex.value] ?? queue.value[0]
      const rest = queue.value.filter((_, idx) => idx !== queueIndex.value)
      for (let i = rest.length - 1; i > 0; i--) {
        const j = Math.floor(Math.random() * (i + 1))
        const temp = rest[i]
        rest[i] = rest[j]
        rest[j] = temp
      }
      queue.value = [current, ...rest]
      queueIndex.value = 0
      queueLen.value = queue.value.length
    }
  }

  async function cycleRepeatMode() {
    if (isTauriConnected.value) {
      try {
        const state = await invoke<RustPlayerState>('cycle_repeat_mode')
        applyRustState(state)
      } catch (err) {
        errorMessage.value = String(err)
      }
    } else {
      repeatMode.value =
        repeatMode.value === 'off' ? 'all' : repeatMode.value === 'all' ? 'one' : 'off'
    }
  }

  async function toggleAutoplayRadio() {
    if (isTauriConnected.value) {
      try {
        const state = await invoke<RustPlayerState>('toggle_autoplay_radio')
        applyRustState(state)
      } catch (err) {
        errorMessage.value = String(err)
      }
    } else {
      autoplayRadio.value = !autoplayRadio.value
    }
  }

  async function toggleLowRamImages() {
    if (isTauriConnected.value) {
      try {
        const state = await invoke<RustPlayerState>('toggle_low_ram_images')
        applyRustState(state)
      } catch (err) {
        errorMessage.value = String(err)
      }
    } else {
      lowRamNoImages.value = !lowRamNoImages.value
    }
  }

  function toggleQueueDrawer() {
    if (rightPanelOpen.value && rightPanelTab.value === 'queue') {
      rightPanelOpen.value = false
    } else {
      rightPanelTab.value = 'queue'
      rightPanelOpen.value = true
    }
  }

  function openRightPanel(tab: RightPanelTab) {
    if (rightPanelOpen.value && rightPanelTab.value === tab) {
      rightPanelOpen.value = false
      return
    }
    rightPanelTab.value = tab
    rightPanelOpen.value = true
    if (tab === 'lyrics') {
      fetchLyrics()
    } else if (tab === 'related') {
      refreshRelatedTracks()
    }
  }

  function setRightPanelTab(tab: RightPanelTab) {
    rightPanelTab.value = tab
    if (tab === 'lyrics') {
      fetchLyrics()
    } else if (tab === 'related') {
      refreshRelatedTracks()
    }
  }

  function toggleFullscreenPlayer(initialTab?: RightPanelTab) {
    isFullscreenPlayer.value = !isFullscreenPlayer.value
    if (initialTab) {
      rightPanelTab.value = initialTab
    }
    if (isFullscreenPlayer.value) {
      if (rightPanelTab.value === 'lyrics') {
        fetchLyrics()
      } else if (rightPanelTab.value === 'related') {
        refreshRelatedTracks()
      }
    }
  }

  const likedTrackIds = computed(() => new Set(likedTracks.value.map((t) => t.video_id)))

  function isTrackLiked(vid: string): boolean {
    return likedTrackIds.value.has(vid)
  }

  async function toggleLikeTrack(track?: TrackItem) {
    const target: TrackItem = track ?? {
      video_id: videoId.value,
      title: currentTrackTitle.value,
      artist: currentTrackArtist.value,
      album: currentTrackAlbum.value || 'YouTube Music',
      duration_text: formatTime(durationSecs.value),
      duration_secs: durationSecs.value,
      thumbnail_url: currentThumbnailUrl.value,
    }
    if (!target.video_id) return

    const wasLiked = likedTrackIds.value.has(target.video_id)
    if (wasLiked) {
      likedTracks.value = likedTracks.value.filter((t) => t.video_id !== target.video_id)
    } else {
      likedTracks.value = [target, ...likedTracks.value]
    }
    showToast(
      translate(language.value, wasLiked ? 'toast.removedFromLiked' : 'toast.addedToLiked'),
      wasLiked ? 'info' : 'success'
    )

    if (isTauriConnected.value) {
      try {
        const updated = await invoke<TrackItem[]>('toggle_like_track', { track: target })
        if (Array.isArray(updated)) {
          likedTracks.value = updated
        }
      } catch (err) {
        errorMessage.value = String(err)
      }
    }
  }

  async function playNextInQueue(track: TrackItem) {
    if (!track.video_id?.trim()) return
    if (isTauriConnected.value) {
      try {
        const updated = await invoke<TrackItem[]>('play_next_in_queue', { track })
        if (Array.isArray(updated)) {
          queue.value = updated
          queueLen.value = updated.length
        }
        showToast(translate(language.value, 'toast.playingNext'), 'success')
      } catch (err) {
        errorMessage.value = String(err)
      }
      return
    }

    const existingIdx = queue.value.findIndex((t) => t.video_id === track.video_id)
    const nextQ = [...queue.value]
    let curIdx = queueIndex.value
    if (nextQ.length === 0) {
      queue.value = [track]
      queueIndex.value = 0
      queueLen.value = 1
      videoId.value = track.video_id
      currentTrackTitle.value = track.title
      currentTrackArtist.value = track.artist
      currentThumbnailUrl.value = track.thumbnail_url
      durationSecs.value = track.duration_secs || 0
    } else {
      if (existingIdx !== -1 && existingIdx !== curIdx) {
        nextQ.splice(existingIdx, 1)
        if (existingIdx < curIdx) curIdx = Math.max(0, curIdx - 1)
      }
      if (existingIdx !== curIdx) {
        nextQ.splice(Math.min(curIdx + 1, nextQ.length), 0, track)
      }
      queue.value = nextQ
      queueIndex.value = curIdx
      queueLen.value = nextQ.length
    }
    showToast(translate(language.value, 'toast.playingNext'), 'success')
  }

  async function addToQueue(track: TrackItem) {
    if (!track.video_id?.trim()) return
    const alreadyInQueue = queue.value.some((t) => t.video_id === track.video_id)
    if (isTauriConnected.value) {
      try {
        const updated = await invoke<TrackItem[]>('add_to_queue', { track })
        if (Array.isArray(updated)) {
          queue.value = updated
          queueLen.value = updated.length
        }
        showToast(
          translate(language.value, alreadyInQueue ? 'toast.alreadyInQueue' : 'toast.addedToQueue'),
          alreadyInQueue ? 'info' : 'success'
        )
      } catch (err) {
        errorMessage.value = String(err)
      }
      return
    }
    if (alreadyInQueue) {
      showToast(translate(language.value, 'toast.alreadyInQueue'), 'info')
      return
    }
    queue.value = [...queue.value, track]
    queueLen.value = queue.value.length
    showToast(translate(language.value, 'toast.addedToQueue'), 'success')
  }

  async function moveQueueItem(fromIndex: number, toIndex: number) {
    if (fromIndex === toIndex) return
    if (isTauriConnected.value) {
      try {
        const updated = await invoke<TrackItem[]>('move_queue_item', { fromIndex, toIndex })
        if (Array.isArray(updated)) {
          queue.value = updated
          queueLen.value = updated.length
        }
      } catch (err) {
        errorMessage.value = String(err)
      }
      return
    }

    if (
      fromIndex < 0 ||
      toIndex < 0 ||
      fromIndex >= queue.value.length ||
      toIndex >= queue.value.length
    ) {
      return
    }
    const nextQ = [...queue.value]
    const [moved] = nextQ.splice(fromIndex, 1)
    nextQ.splice(toIndex, 0, moved)
    let cur = queueIndex.value
    if (cur === fromIndex) {
      cur = toIndex
    } else if (fromIndex < cur && toIndex >= cur) {
      cur -= 1
    } else if (fromIndex > cur && toIndex <= cur) {
      cur += 1
    }
    queue.value = nextQ
    queueIndex.value = cur
    queueLen.value = nextQ.length
  }

  async function playTrackWithRadio(track: TrackItem, sourceLabel?: string) {
    if (!track.video_id?.trim()) return
    if (isTauriConnected.value) {
      try {
        const state = await invoke<RustPlayerState>('play_track_with_radio', {
          track,
          sourceLabel: sourceLabel ?? null,
        })
        applyRustState(state)
      } catch (err) {
        errorMessage.value = String(err)
      }
      return
    }

    queue.value = [track]
    queueLen.value = 1
    queueIndex.value = 0
    videoId.value = track.video_id
    currentTrackTitle.value = track.title
    currentTrackArtist.value = track.artist
    currentThumbnailUrl.value = track.thumbnail_url
    positionSecs.value = 0
    durationSecs.value = track.duration_secs || 0
    autoplayRadio.value = true
    queueSourceLabel.value =
      sourceLabel?.trim() || (track.artist ? `Radio • ${track.artist}` : 'Radio')
    isPlaying.value = true
  }

  async function startRadioFromTrack(seedTrack?: TrackItem) {
    const target: TrackItem = seedTrack ?? {
      video_id: videoId.value,
      title: currentTrackTitle.value,
      artist: currentTrackArtist.value,
      album: currentTrackAlbum.value || '',
      duration_text: formatTime(durationSecs.value),
      duration_secs: durationSecs.value,
      thumbnail_url: currentThumbnailUrl.value,
    }
    if (!target.video_id?.trim()) return
    await playTrackWithRadio(target)
  }

  let latestStatsRequestId = 0
  async function loadListeningStats(period?: StatsPeriod): Promise<boolean> {
    const resolvedPeriod = period ?? statsPeriod.value
    statsPeriod.value = resolvedPeriod
    const requestId = ++latestStatsRequestId

    if (!isTauriConnected.value) {
      isLoadingStats.value = false
      listeningStats.value = {
        period: resolvedPeriod,
        total_plays: 0,
        total_listened_secs: 0,
        unique_tracks: 0,
        unique_artists: 0,
        top_tracks: [],
        top_artists: [],
        recent_tracks: [],
      }
      return true
    }

    isLoadingStats.value = true
    try {
      const stats = await invoke<ListeningStats>('get_listening_stats', {
        period: resolvedPeriod,
      })
      if (requestId !== latestStatsRequestId) return false
      listeningStats.value = stats
      if (stats.recent_tracks.length > 0 || resolvedPeriod === 'all') {
        recentTracks.value = stats.recent_tracks.map((r) => r.track)
      } else if (recentTracks.value.length === 0) {
        refreshRecentTracks()
      }
      return true
    } catch (err) {
      if (requestId !== latestStatsRequestId) return false
      errorMessage.value = String(err)
      return false
    } finally {
      if (requestId === latestStatsRequestId) {
        isLoadingStats.value = false
      }
    }
  }

  async function clearListeningHistory(): Promise<boolean> {
    if (isClearingStats.value) return false
    isClearingStats.value = true
    latestStatsRequestId += 1
    latestRecentRequestId += 1
    isLoadingStats.value = false
    try {
      if (isTauriConnected.value) {
        await invoke('clear_listening_history')
      }
      latestStatsRequestId += 1
      latestRecentRequestId += 1
      listeningStats.value = {
        period: statsPeriod.value,
        total_plays: 0,
        total_listened_secs: 0,
        unique_tracks: 0,
        unique_artists: 0,
        top_tracks: [],
        top_artists: [],
        recent_tracks: [],
      }
      recentTracks.value = []
      showToast(translate(language.value, 'toast.historyCleared'), 'info')
      return true
    } catch (err) {
      errorMessage.value = String(err)
      return false
    } finally {
      isClearingStats.value = false
    }
  }

  async function loadLocalPlaylists() {
    if (!isTauriConnected.value) return
    try {
      const lists = await invoke<LocalPlaylist[]>('get_local_playlists')
      if (Array.isArray(lists)) {
        localPlaylists.value = lists
      }
    } catch {
      // Non-fatal
    }
  }

  async function createPlaylist(
    title: string,
    syncYoutube = false,
    initialTrack?: TrackItem | null
  ): Promise<PlaylistItem | null> {
    const trimmed = title.trim()
    if (!trimmed) return null

    if (isTauriConnected.value) {
      try {
        const created = await invoke<PlaylistItem>('create_playlist', {
          title: trimmed,
          syncYoutube,
        })
        if (initialTrack && initialTrack.video_id?.trim()) {
          await invoke('add_track_to_playlist', {
            playlistId: created.playlist_id,
            track: initialTrack,
          })
        }
        await loadUserPlaylists()
        showToast(
          translate(language.value, 'toast.playlistCreated', { name: created.title }),
          'success'
        )
        return created
      } catch (err) {
        errorMessage.value = String(err)
        throw err
      }
    }

    const id = `LOCAL_${Date.now()}`
    const tracks = initialTrack ? [initialTrack] : []
    const localPl: LocalPlaylist = {
      id,
      title: trimmed,
      tracks,
      created_at_unix: Math.floor(Date.now() / 1000),
    }
    localPlaylists.value = [...localPlaylists.value, localPl]
    const item: PlaylistItem = {
      playlist_id: id,
      title: trimmed,
      subtitle: translate(language.value, 'library.localPlaylist'),
      track_count_text: translate(language.value, 'library.tracksCount', { n: tracks.length }),
      thumbnail_url: initialTrack?.thumbnail_url || '',
    }
    userPlaylists.value = [item, ...userPlaylists.value]
    showToast(translate(language.value, 'toast.playlistCreated', { name: trimmed }), 'success')
    return item
  }

  async function addTrackToPlaylist(
    playlistId: string,
    track: TrackItem,
    playlistTitle?: string
  ) {
    if (!playlistId.trim() || !track.video_id?.trim()) return
    const resolvedName =
      playlistTitle ||
      userPlaylists.value.find((p) => p.playlist_id === playlistId)?.title ||
      playlistId

    if (isTauriConnected.value) {
      try {
        await invoke('add_track_to_playlist', { playlistId, track })
        await loadUserPlaylists()
        if (selectedPlaylistId.value === playlistId) {
          const current = userPlaylists.value.find((p) => p.playlist_id === playlistId)
          if (current) {
            await loadPlaylistTracks(current)
          }
        }
        showToast(
          translate(language.value, 'toast.addedToPlaylist', { name: resolvedName }),
          'success'
        )
      } catch (err) {
        errorMessage.value = String(err)
      }
      return
    }

    const target = localPlaylists.value.find((p) => p.id === playlistId)
    if (target && !target.tracks.some((t) => t.video_id === track.video_id)) {
      target.tracks = [...target.tracks, track]
      if (selectedPlaylistId.value === playlistId) {
        selectedPlaylistTracks.value = [...target.tracks]
      }
    }
    showToast(
      translate(language.value, 'toast.addedToPlaylist', { name: resolvedName }),
      'success'
    )
  }

  async function removeTrackFromPlaylist(playlistId: string, targetVideoId: string) {
    if (!playlistId.trim() || !targetVideoId.trim()) return
    if (isTauriConnected.value) {
      try {
        const updated = await invoke<TrackItem[]>('remove_track_from_playlist', {
          playlistId,
          videoId: targetVideoId,
        })
        selectedPlaylistTracks.value = Array.isArray(updated) ? updated : []
        await loadUserPlaylists()
        showToast(translate(language.value, 'toast.removedFromPlaylist'), 'info')
      } catch (err) {
        errorMessage.value = String(err)
      }
      return
    }

    const target = localPlaylists.value.find((p) => p.id === playlistId)
    if (target) {
      target.tracks = target.tracks.filter((t) => t.video_id !== targetVideoId)
      selectedPlaylistTracks.value = [...target.tracks]
    }
    showToast(translate(language.value, 'toast.removedFromPlaylist'), 'info')
  }

  async function deleteLocalPlaylist(playlistId: string) {
    if (!playlistId.trim()) return
    if (isTauriConnected.value) {
      try {
        const remaining = await invoke<LocalPlaylist[]>('delete_local_playlist', { playlistId })
        if (Array.isArray(remaining)) {
          localPlaylists.value = remaining
        }
        if (selectedPlaylistId.value === playlistId) {
          selectedPlaylistId.value = ''
          selectedPlaylistTitle.value = ''
          selectedPlaylistTracks.value = []
        }
        await loadUserPlaylists()
        showToast(translate(language.value, 'toast.playlistDeleted'), 'info')
      } catch (err) {
        errorMessage.value = String(err)
      }
      return
    }

    localPlaylists.value = localPlaylists.value.filter((p) => p.id !== playlistId)
    userPlaylists.value = userPlaylists.value.filter((p) => p.playlist_id !== playlistId)
    if (selectedPlaylistId.value === playlistId) {
      selectedPlaylistId.value = ''
      selectedPlaylistTitle.value = ''
      selectedPlaylistTracks.value = []
    }
    showToast(translate(language.value, 'toast.playlistDeleted'), 'info')
  }

  async function copyTrackLink(track: TrackItem) {
    if (!track.video_id?.trim()) return
    const url = `https://music.youtube.com/watch?v=${track.video_id.trim()}`
    let copied = false
    try {
      if (typeof navigator !== 'undefined' && navigator.clipboard?.writeText) {
        await navigator.clipboard.writeText(url)
        copied = true
      }
    } catch {
      copied = false
    }

    if (!copied && typeof document !== 'undefined') {
      try {
        const textarea = document.createElement('textarea')
        textarea.value = url
        textarea.style.position = 'fixed'
        textarea.style.opacity = '0'
        document.body.appendChild(textarea)
        textarea.focus()
        textarea.select()
        copied = document.execCommand('copy')
        document.body.removeChild(textarea)
      } catch {
        copied = false
      }
    }

    if (copied) {
      showToast(translate(language.value, 'toast.linkCopied'), 'success')
    }
  }

  async function dismissError() {
    errorMessage.value = null
    if (isTauriConnected.value) {
      try {
        const state = await invoke<RustPlayerState>('clear_error')
        applyRustState(state)
      } catch {
        // Already cleared locally
      }
    }
  }

  async function openLoginWindow() {
    authError.value = null
    if (!isTauriConnected.value) return
    try {
      await invoke('open_login_window')
    } catch (err) {
      authError.value = String(err)
    }
  }

  async function setManualCookie(cookieStr: string): Promise<boolean> {
    authError.value = null
    if (!isTauriConnected.value) return false
    try {
      const status = await invoke<AuthStatus>('set_manual_cookie', { cookieStr })
      authStatus.value = status
      // Backend emits `auth-state-changed` which triggers feed/library refresh
      return true
    } catch (err) {
      authError.value = String(err)
      return false
    }
  }

  async function logout() {
    authError.value = null
    if (!isTauriConnected.value) return
    try {
      const status = await invoke<AuthStatus>('logout_auth')
      authStatus.value = status
      // Backend emits `auth-state-changed` which triggers feed/library refresh
    } catch (err) {
      authError.value = String(err)
      errorMessage.value = String(err)
    }
  }

  async function loadHomeFeed() {
    if (!isTauriConnected.value) return
    activeContentRequests.value += 1
    try {
      const sections = await invoke<HomeSection[]>('get_home_feed')
      if (Array.isArray(sections)) {
        homeSections.value = sections
      }
    } catch (err) {
      errorMessage.value = String(err)
    } finally {
      activeContentRequests.value = Math.max(0, activeContentRequests.value - 1)
    }
  }

  async function queryTracks(query: string, filter?: SearchFilter): Promise<TrackItem[]> {
    const trimmed = query.trim()
    if (!trimmed) return []
    if (!isTauriConnected.value) {
      return []
    }
    try {
      return await invoke<TrackItem[]>('search_youtube_music', {
        query: trimmed,
        filter: filter ?? 'all',
      })
    } catch (err) {
      errorMessage.value = String(err)
      return []
    }
  }

  async function loadExploreFeed(query = 'New music releases') {
    activeContentRequests.value += 1
    try {
      exploreResults.value = await queryTracks(query, 'all')
    } catch (err) {
      errorMessage.value = String(err)
    } finally {
      activeContentRequests.value = Math.max(0, activeContentRequests.value - 1)
    }
  }

  async function searchMusic(query: string, filterOverride?: SearchFilter) {
    const trimmed = query.trim()
    if (!trimmed) return
    if (filterOverride) {
      searchFilter.value = filterOverride
    }
    activeContentRequests.value += 1
    try {
      searchResults.value = await queryTracks(trimmed, searchFilter.value)
    } catch (err) {
      errorMessage.value = String(err)
    } finally {
      activeContentRequests.value = Math.max(0, activeContentRequests.value - 1)
    }
  }

  async function loadLikedMusic() {
    if (!isTauriConnected.value) return
    activeContentRequests.value += 1
    try {
      const items = await invoke<TrackItem[]>('get_liked_music')
      if (Array.isArray(items)) {
        likedTracks.value = items
      }
    } catch (err) {
      errorMessage.value = String(err)
    } finally {
      activeContentRequests.value = Math.max(0, activeContentRequests.value - 1)
    }
  }

  async function loadUserPlaylists() {
    if (!isTauriConnected.value) return
    activeContentRequests.value += 1
    try {
      const [listsRes] = await Promise.allSettled([
        invoke<PlaylistItem[]>('get_user_playlists'),
        loadLocalPlaylists(),
      ])
      if (listsRes.status === 'fulfilled' && Array.isArray(listsRes.value)) {
        userPlaylists.value = listsRes.value
      } else if (listsRes.status === 'rejected') {
        // Keep local playlists visible if remote Innertube fetch fails
        if (localPlaylists.value.length > 0) {
          userPlaylists.value = localPlaylists.value.map((lp) => ({
            playlist_id: lp.id,
            title: lp.title,
            subtitle: translate(language.value, 'library.localPlaylist'),
            track_count_text: translate(language.value, 'library.tracksCount', {
              n: lp.tracks.length,
            }),
            thumbnail_url: lp.tracks[0]?.thumbnail_url || '',
          }))
        } else {
          userPlaylists.value = []
        }
      }
    } catch (err) {
      errorMessage.value = String(err)
    } finally {
      activeContentRequests.value = Math.max(0, activeContentRequests.value - 1)
    }
  }

  async function loadPlaylistTracks(playlist: PlaylistItem) {
    selectedPlaylistId.value = playlist.playlist_id
    selectedPlaylistTitle.value = playlist.title
    if (!isTauriConnected.value) {
      const local = localPlaylists.value.find((p) => p.id === playlist.playlist_id)
      selectedPlaylistTracks.value = local ? [...local.tracks] : []
      return
    }
    activeContentRequests.value += 1
    try {
      selectedPlaylistTracks.value = await invoke<TrackItem[]>('get_playlist_tracks', {
        playlistId: playlist.playlist_id,
      })
    } catch (err) {
      errorMessage.value = String(err)
    } finally {
      activeContentRequests.value = Math.max(0, activeContentRequests.value - 1)
    }
  }

  async function playTrackList(tracks: TrackItem[], startIndex = 0, sourceLabel?: string) {
    if (!tracks.length) return
    if (isTauriConnected.value) {
      try {
        const state = await invoke<RustPlayerState>('play_track_list', {
          tracks,
          startIndex,
          sourceLabel: sourceLabel ?? null,
        })
        applyRustState(state)
      } catch (err) {
        errorMessage.value = String(err)
      }
    } else {
      const safeStart = Math.max(0, Math.min(startIndex, tracks.length - 1))
      queue.value = [...tracks]
      queueLen.value = tracks.length
      queueIndex.value = safeStart
      const chosen = tracks[safeStart] ?? tracks[0]
      videoId.value = chosen.video_id
      currentTrackTitle.value = chosen.title
      currentTrackArtist.value = chosen.artist
      currentThumbnailUrl.value = chosen.thumbnail_url
      positionSecs.value = 0
      durationSecs.value = chosen.duration_secs || 0
      queueSourceLabel.value = sourceLabel?.trim() || 'Queue'
      isPlaying.value = true
    }
  }

  async function togglePlay() {
    if (isTauriConnected.value) {
      try {
        const state = await invoke<RustPlayerState>('toggle_play')
        applyRustState(state)
      } catch (err) {
        errorMessage.value = String(err)
      }
    } else if (videoId.value) {
      isPlaying.value = !isPlaying.value
    }
  }

  async function nextTrack() {
    if (isTauriConnected.value) {
      try {
        const state = await invoke<RustPlayerState>('next_track')
        applyRustState(state)
      } catch (err) {
        errorMessage.value = String(err)
      }
    } else if (queue.value.length > 0) {
      queueIndex.value = (queueIndex.value + 1) % queue.value.length
      const next = queue.value[queueIndex.value]
      currentTrackTitle.value = next.title
      currentTrackArtist.value = next.artist
      currentThumbnailUrl.value = next.thumbnail_url
      videoId.value = next.video_id
      durationSecs.value = next.duration_secs || 0
      positionSecs.value = 0
      isPlaying.value = true
    }
  }

  async function prevTrack() {
    if (isTauriConnected.value) {
      try {
        const state = await invoke<RustPlayerState>('prev_track')
        applyRustState(state)
      } catch (err) {
        errorMessage.value = String(err)
      }
    } else if (queue.value.length > 0) {
      queueIndex.value = (queueIndex.value + queue.value.length - 1) % queue.value.length
      const prev = queue.value[queueIndex.value]
      currentTrackTitle.value = prev.title
      currentTrackArtist.value = prev.artist
      currentThumbnailUrl.value = prev.thumbnail_url
      videoId.value = prev.video_id
      durationSecs.value = prev.duration_secs || 0
      positionSecs.value = 0
      isPlaying.value = true
    }
  }

  async function setVolume(newVolume: number) {
    const clamped = Math.max(0, Math.min(1, newVolume))
    volume.value = clamped
    if (isTauriConnected.value) {
      try {
        const state = await invoke<RustPlayerState>('set_volume', { volume: clamped })
        applyRustState(state)
      } catch (err) {
        errorMessage.value = String(err)
      }
    }
  }

  async function seekTo(seconds: number) {
    const clamped = Math.max(0, Math.min(durationSecs.value || 1, seconds))
    positionSecs.value = clamped
    if (isTauriConnected.value) {
      try {
        const state = await invoke<RustPlayerState>('seek_to', { positionSecs: clamped })
        applyRustState(state)
      } catch (err) {
        errorMessage.value = String(err)
      }
    }
  }

  async function playYoutubeVideo(urlOrId: string, title?: string, artist?: string) {
    const trimmed = urlOrId.trim()
    if (!trimmed) return
    if (isTauriConnected.value) {
      try {
        const state = await invoke<RustPlayerState>('play_youtube_video', {
          videoId: trimmed,
          title: title ?? null,
          artist: artist ?? null,
        })
        applyRustState(state)
      } catch (err) {
        errorMessage.value = String(err)
      }
    } else {
      videoId.value = trimmed
      currentTrackTitle.value = title || `YouTube Stream (${trimmed})`
      currentTrackArtist.value = artist || 'YouTube Music Direct Stream'
      positionSecs.value = 0
      isPlaying.value = true
    }
  }

  function cleanupStore() {
    if (unlistenPlayerFn) {
      unlistenPlayerFn()
      unlistenPlayerFn = null
    }
    if (unlistenQueueFn) {
      unlistenQueueFn()
      unlistenQueueFn = null
    }
    if (unlistenLikedFn) {
      unlistenLikedFn()
      unlistenLikedFn = null
    }
    if (unlistenAuthFn) {
      unlistenAuthFn()
      unlistenAuthFn = null
    }
    for (const timer of toastTimers.values()) {
      clearTimeout(timer)
    }
    toastTimers.clear()
  }

  return {
    theme,
    toggleTheme,
    setTheme,
    language,
    setLanguage,
    toggleLanguage,
    isPlaying,
    currentTrackTitle,
    currentTrackArtist,
    currentTrackAlbum,
    currentThumbnailUrl,
    volume,
    queueIndex,
    queueLen,
    videoId,
    positionSecs,
    durationSecs,
    isLoading,
    audioQualityLabel,
    bufferSizeMb,
    repeatMode,
    autoplayRadio,
    lowRamNoImages,
    queueSourceLabel,
    sleepTimerRemainingSecs,
    queue,
    rightPanelOpen,
    rightPanelTab,
    isQueueDrawerOpen,
    isFullscreenPlayer,
    searchFilter,
    lyrics,
    isLoadingLyrics,
    relatedTracks,
    isLoadingRelated,
    errorMessage,
    isTauriConnected,
    lastSyncTimestamp,
    authStatus,
    authError,
    homeSections,
    exploreResults,
    searchResults,
    likedTracks,
    userPlaylists,
    localPlaylists,
    selectedPlaylistId,
    selectedPlaylistTracks,
    selectedPlaylistTitle,
    isFetchingContent,
    toasts,
    contextMenu,
    playlistModal,
    listeningStats,
    statsPeriod,
    isLoadingStats,
    isClearingStats,
    recentTracks,
    pendingArtistSearch,
    formatTime,
    showToast,
    dismissToast,
    openContextMenu,
    closeContextMenu,
    openPlaylistModal,
    closePlaylistModal,
    requestArtistSearch,
    initStore,
    fetchQueue,
    fetchLyrics,
    refreshRelatedTracks,
    refreshRecentTracks,
    playQueueIndex,
    removeFromQueue,
    clearQueue,
    shuffleQueue,
    cycleRepeatMode,
    toggleAutoplayRadio,
    toggleLowRamImages,
    setSleepTimer,
    toggleQueueDrawer,
    openRightPanel,
    setRightPanelTab,
    toggleFullscreenPlayer,
    isTrackLiked,
    toggleLikeTrack,
    playNextInQueue,
    addToQueue,
    moveQueueItem,
    playTrackWithRadio,
    playTrackList,
    startRadioFromTrack,
    loadListeningStats,
    clearListeningHistory,
    loadLocalPlaylists,
    createPlaylist,
    addTrackToPlaylist,
    removeTrackFromPlaylist,
    deleteLocalPlaylist,
    copyTrackLink,
    dismissError,
    openLoginWindow,
    setManualCookie,
    logout,
    loadHomeFeed,
    queryTracks,
    loadExploreFeed,
    searchMusic,
    loadLikedMusic,
    loadUserPlaylists,
    loadPlaylistTracks,
    togglePlay,
    nextTrack,
    prevTrack,
    setVolume,
    seekTo,
    playYoutubeVideo,
    cleanupStore,
  }
})
