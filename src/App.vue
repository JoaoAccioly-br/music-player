<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import {
  ChevronDown,
  ChevronRight,
  Cloud,
  HardDrive,
  Heart,
  Link2,
  Loader2,
  MessageSquareQuote,
  Moon,
  MoreHorizontal,
  Music2,
  Pause,
  Play,
  Plus,
  Radio,
  RefreshCw,
  Repeat,
  Repeat1,
  Shuffle,
  SkipBack,
  SkipForward,
  Sun,
  Timer,
  Trash2,
  Volume2,
  VolumeX,
  X,
} from 'lucide-vue-next'
import HeaderBar, { type MainTab } from './components/HeaderBar.vue'
import TrackCard from './components/TrackCard.vue'
import QueueDrawer from './components/QueueDrawer.vue'
import PlayerBar from './components/PlayerBar.vue'
import AuthModal from './components/AuthModal.vue'
import TrackContextMenu from './components/TrackContextMenu.vue'
import ToastContainer from './components/ToastContainer.vue'
import StatsView from './components/StatsView.vue'
import PlaylistModal from './components/PlaylistModal.vue'
import SleepTimerPopover from './components/SleepTimerPopover.vue'
import { useI18n, type TranslationKey } from './i18n'
import { extractSearchArtists, isValidArtistName } from './utils/searchArtists'
import {
  computeActiveLyricIndex,
  formatTime,
  getLyricLineSeekSecs,
  getPastelGradient,
  usePlayerStore,
  type PlaylistItem,
  type SearchFilter,
  type TrackItem,
} from './stores/player'

const player = usePlayerStore()
const { t } = useI18n()

const headerBarRef = ref<InstanceType<typeof HeaderBar> | null>(null)
const activeTab = ref<MainTab>('home')
const searchQuery = ref('')
const isSearchActive = ref(false)
const showLyricsMainView = ref(false)
const showAuthModal = ref(false)
const showCustomStreamModal = ref(false)
const youtubeInputUrl = ref('')

// Home & Explore & Library UI state
type HomeMoodId = 'all' | 'relax' | 'focus' | 'energy' | 'gaming'
type ExploreCategoryId = 'newReleases' | 'charts' | 'moods'

const activeHomeMood = ref<HomeMoodId>('all')
const activeExploreCategory = ref<ExploreCategoryId>('newReleases')
const activeLibraryFilter = ref<'playlists' | 'albums' | 'artists' | 'songs'>('playlists')
const selectedPlaylistSectionRef = ref<HTMLElement | null>(null)

const showAllListenAgain = ref(false)
const showAllExplore = ref(false)
const expandedHomeShelves = ref<Record<number, boolean>>({})

const confirmingDeletePlaylist = ref(false)
let confirmDeletePlaylistTimer: ReturnType<typeof setTimeout> | null = null

// Fullscreen Sleep Timer Popover + Mute Memory
const fullscreenSleepAnchor = ref<'top' | 'bottom' | null>(null)
const fullscreenTopSleepRef = ref<HTMLElement | null>(null)
const fullscreenBottomSleepRef = ref<HTMLElement | null>(null)
const previousVolume = ref(0.8)

const homeMoods: Array<{
  id: HomeMoodId
  labelKey: TranslationKey
  query: string
  pillClass: string
}> = [
  {
    id: 'all',
    labelKey: 'home.moodAll',
    query: '',
    pillClass: 'bg-[#EBE5FF] text-[#5B3FD9] dark:bg-[#2A2248] dark:text-[#C4B5FD]',
  },
  {
    id: 'relax',
    labelKey: 'home.moodRelax',
    query: 'Chill Lofi Relax',
    pillClass: 'bg-[#EBE5FF] text-[#5B3FD9] dark:bg-[#2A2248] dark:text-[#C4B5FD]',
  },
  {
    id: 'focus',
    labelKey: 'home.moodFocus',
    query: 'Deep Focus Ambient Study',
    pillClass: 'bg-[#DCF7EC] text-[#147A56] dark:bg-[#1B3530] dark:text-[#86EFAC]',
  },
  {
    id: 'energy',
    labelKey: 'home.moodEnergy',
    query: 'Upbeat Electronic Workout',
    pillClass: 'bg-[#FDE8D7] text-[#B85418] dark:bg-[#3A2722] dark:text-[#FDBA74]',
  },
  {
    id: 'gaming',
    labelKey: 'home.moodGaming',
    query: 'Synthwave Gaming Mix',
    pillClass: 'bg-[#DFEEFF] text-[#1D5FBF] dark:bg-[#1E2D48] dark:text-[#93C5FD]',
  },
]

const exploreMoodPills: Array<{
  id: string
  labelKey: TranslationKey
  query: string
  bg: string
}> = [
  {
    id: 'relax',
    labelKey: 'home.moodRelax',
    query: 'Chill Relax Music Mix',
    bg: 'bg-[#EBE5FF] text-[#5B3FD9] dark:bg-[#2A2248] dark:text-[#C4B5FD]',
  },
  {
    id: 'focus',
    labelKey: 'home.moodFocus',
    query: 'Deep Focus Music Mix',
    bg: 'bg-[#DCF7EC] text-[#147A56] dark:bg-[#1B3530] dark:text-[#86EFAC]',
  },
  {
    id: 'energy',
    labelKey: 'home.moodEnergy',
    query: 'Energize Upbeat Music Mix',
    bg: 'bg-[#FDE8D7] text-[#B85418] dark:bg-[#3A2722] dark:text-[#FDBA74]',
  },
  {
    id: 'gaming',
    labelKey: 'home.moodGaming',
    query: 'Gaming Synthwave Music Mix',
    bg: 'bg-[#DFEEFF] text-[#1D5FBF] dark:bg-[#1E2D48] dark:text-[#93C5FD]',
  },
  {
    id: 'workout',
    labelKey: 'explore.moodWorkout',
    query: 'Workout Motivation Music Mix',
    bg: 'bg-[#FFE4E6] text-[#BE123C] dark:bg-[#3B1D2A] dark:text-[#FDA4AF]',
  },
  {
    id: 'sleep',
    labelKey: 'explore.moodSleep',
    query: 'Calm Ambient Sleep Music',
    bg: 'bg-[#E5E7EB] text-[#374151] dark:bg-[#262936] dark:text-[#D1D5DB]',
  },
  {
    id: 'party',
    labelKey: 'explore.moodParty',
    query: 'Party Dance Hits Mix',
    bg: 'bg-[#FCE7F3] text-[#9D174D] dark:bg-[#381E34] dark:text-[#F9A8D4]',
  },
  {
    id: 'commute',
    labelKey: 'explore.moodCommute',
    query: 'Roadtrip Commute Indie Pop Mix',
    bg: 'bg-[#FEF3C7] text-[#92400E] dark:bg-[#362C1E] dark:text-[#FCD34D]',
  },
  {
    id: 'electronic',
    labelKey: 'explore.moodElectronic',
    query: 'Electronic House Synthwave Mix',
    bg: 'bg-[#E0E7FF] text-[#3730A3] dark:bg-[#222647] dark:text-[#A5B4FC]',
  },
  {
    id: 'rock',
    labelKey: 'explore.moodRock',
    query: 'Alternative Classic Rock Hits',
    bg: 'bg-[#FEE2E2] text-[#991B1B] dark:bg-[#382024] dark:text-[#FCA5A5]',
  },
  {
    id: 'mpb',
    labelKey: 'explore.moodMpb',
    query: 'MPB Brazilian Music Classics',
    bg: 'bg-[#D1FAE5] text-[#065F46] dark:bg-[#19352D] dark:text-[#6EE7B7]',
  },
  {
    id: 'hiphop',
    labelKey: 'explore.moodHipHop',
    query: 'Hip-Hop Rap Top Tracks',
    bg: 'bg-[#EDE9FE] text-[#5B21B6] dark:bg-[#2B2146] dark:text-[#C4B5FD]',
  },
]

const searchFilterOptions: Array<{ id: SearchFilter; labelKey: TranslationKey }> = [
  { id: 'all', labelKey: 'search.filterAll' },
  { id: 'songs', labelKey: 'search.filterSongs' },
  { id: 'videos', labelKey: 'search.filterVideos' },
  { id: 'albums', labelKey: 'search.filterAlbums' },
  { id: 'artists', labelKey: 'search.filterArtists' },
  { id: 'playlists', labelKey: 'search.filterPlaylists' },
]

const libraryFilterOptions: Array<{
  id: 'playlists' | 'albums' | 'artists' | 'songs'
  labelKey: TranslationKey
}> = [
  { id: 'playlists', labelKey: 'library.playlists' },
  { id: 'albums', labelKey: 'library.albums' },
  { id: 'artists', labelKey: 'library.artists' },
  { id: 'songs', labelKey: 'library.songs' },
]

const greetingText = computed(() => {
  const hour = new Date().getHours()
  const salutation =
    hour < 12
      ? t('greeting.morning')
      : hour < 18
        ? t('greeting.afternoon')
        : t('greeting.evening')
  const rawHint = (player.authStatus.account_hint || '').trim()
  const userName =
    rawHint && rawHint !== 'Não conectado' && !rawHint.includes('SAPISID')
      ? rawHint.split('@')[0]
      : t('greeting.guest')
  return `${salutation}, ${userName}`
})

// Real "Listen Again": recentTracks when non-empty, otherwise real homeSections (never mocked)
const listenAgainAllTracks = computed<TrackItem[]>(() => {
  if (activeHomeMood.value === 'all' && player.recentTracks.length > 0) {
    return player.recentTracks
  }
  return player.homeSections.flatMap((s) => s.items)
})

const listenAgainTracks = computed<TrackItem[]>(() =>
  showAllListenAgain.value ? listenAgainAllTracks.value : listenAgainAllTracks.value.slice(0, 5)
)

const exploreAllTracks = computed<TrackItem[]>(() => {
  if (player.exploreResults.length > 0) {
    return player.exploreResults
  }
  return player.homeSections.flatMap((s) => s.items)
})

const exploreTracks = computed<TrackItem[]>(() =>
  showAllExplore.value ? exploreAllTracks.value : exploreAllTracks.value.slice(0, 5)
)

const activeExploreCategoryLabel = computed(() => {
  if (activeExploreCategory.value === 'moods') return t('explore.moodsAndGenres')
  if (activeExploreCategory.value === 'charts') return t('home.quickPicks')
  return t('explore.newReleases')
})

const libraryAllTracks = computed<TrackItem[]>(() => {
  const seen = new Set<string>()
  const merged: TrackItem[] = []
  const sources = [
    ...player.likedTracks,
    ...player.selectedPlaylistTracks,
    ...player.recentTracks,
    ...player.homeSections.flatMap((s) => s.items),
  ]
  for (const track of sources) {
    if (track.video_id && !seen.has(track.video_id)) {
      seen.add(track.video_id)
      merged.push(track)
    }
  }
  return merged
})

const libraryAlbums = computed(() => {
  const groups = new Map<
    string,
    { id: string; title: string; artist: string; thumbnail_url: string; tracks: TrackItem[] }
  >()
  for (const track of libraryAllTracks.value) {
    const albumName = (track.album || '').trim()
    if (!albumName || albumName === 'YouTube Music' || albumName === 'Single') continue
    const existing = groups.get(albumName)
    if (existing) {
      existing.tracks.push(track)
    } else {
      groups.set(albumName, {
        id: `album:${albumName}`,
        title: albumName,
        artist: track.artist,
        thumbnail_url: track.thumbnail_url,
        tracks: [track],
      })
    }
  }
  return Array.from(groups.values())
})

const libraryArtists = computed(() => {
  const groups = new Map<
    string,
    { id: string; name: string; thumbnail_url: string; tracks: TrackItem[] }
  >()
  for (const track of libraryAllTracks.value) {
    const artistName = (track.artist || '').trim()
    if (!isValidArtistName(artistName)) continue
    const key = artistName.toLowerCase()
    const existing = groups.get(key)
    if (existing) {
      if (!existing.thumbnail_url && track.thumbnail_url) {
        existing.thumbnail_url = track.thumbnail_url
      }
      existing.tracks.push(track)
    } else {
      groups.set(key, {
        id: `artist:${artistName}`,
        name: artistName,
        thumbnail_url: track.thumbnail_url,
        tracks: [track],
      })
    }
  }
  return Array.from(groups.values())
})

const isSelectedLocalPlaylist = computed(() =>
  player.selectedPlaylistId.startsWith('LOCAL_')
)

// Real search results only — zero fallback to homeSections or hardcoded artists
const displayedSearchResults = computed<TrackItem[]>(() => player.searchResults)

const topSearchResult = computed<TrackItem | null>(() => displayedSearchResults.value[0] ?? null)

const searchArtists = computed<Array<{ name: string; thumbnail_url: string; gradient: string }>>(
  () =>
    extractSearchArtists(displayedSearchResults.value, 5).map((artist, idx) => ({
      ...artist,
      gradient: getPastelGradient(artist.name + idx),
    }))
)

const currentTrackItem = computed<TrackItem | null>(() => {
  if (!player.videoId) return null
  const fromQueue = player.queue[player.queueIndex]
  if (fromQueue && fromQueue.video_id === player.videoId) {
    return fromQueue
  }
  return {
    video_id: player.videoId,
    title: player.currentTrackTitle || player.videoId,
    artist: player.currentTrackArtist || '',
    album: player.currentTrackAlbum || '',
    duration_text: player.durationSecs > 0 ? formatTime(player.durationSecs) : '',
    duration_secs: player.durationSecs,
    thumbnail_url: player.currentThumbnailUrl,
  }
})

const fullscreenSourceLabel = computed(() => {
  if (player.queueSourceLabel?.trim()) return player.queueSourceLabel.trim()
  if (player.currentTrackArtist?.trim()) return `Radio • ${player.currentTrackArtist.trim()}`
  return t('queue.nowPlaying')
})

const sleepTimerBadge = computed(() => {
  if (player.sleepTimerRemainingSecs === null) return null
  return formatTime(player.sleepTimerRemainingSecs)
})

const repeatTooltip = computed(() => {
  if (player.repeatMode === 'one') return t('player.repeatOne')
  if (player.repeatMode === 'all') return t('player.repeatAll')
  return t('player.repeatOff')
})

const activeLyricIndex = computed(() => {
  if (!showLyricsMainView.value || player.isFullscreenPlayer) return -1
  return computeActiveLyricIndex(player.lyrics, player.positionSecs, player.durationSecs)
})

const lyricLineEls = new Map<number, HTMLElement>()
function setLyricLineRef(el: unknown, idx: number) {
  if (el instanceof HTMLElement) {
    lyricLineEls.set(idx, el)
  } else {
    lyricLineEls.delete(idx)
  }
}

async function scrollActiveLyricIntoView(idx: number) {
  if (idx < 0 || !showLyricsMainView.value) return
  await nextTick()
  lyricLineEls.get(idx)?.scrollIntoView({ behavior: 'smooth', block: 'center' })
}

watch(activeLyricIndex, (idx) => {
  scrollActiveLyricIntoView(idx)
})

watch(showLyricsMainView, (visible) => {
  if (visible && activeLyricIndex.value >= 0) {
    scrollActiveLyricIntoView(activeLyricIndex.value)
  }
})

// Watch cross-view artist search requests (from TrackContextMenu & StatsView)
watch(
  () => player.pendingArtistSearch,
  async (artist) => {
    const trimmed = (artist || '').trim()
    if (!trimmed) return
    player.pendingArtistSearch = null
    if (!isValidArtistName(trimmed)) return
    player.isFullscreenPlayer = false
    showLyricsMainView.value = false
    searchQuery.value = trimmed
    isSearchActive.value = true
    await player.searchMusic(trimmed, 'all')
  }
)

watch(
  () => player.isFullscreenPlayer,
  (isFullscreen) => {
    if (!isFullscreen) {
      fullscreenSleepAnchor.value = null
    }
  }
)

watch(
  () => player.selectedPlaylistId,
  () => {
    confirmingDeletePlaylist.value = false
    if (confirmDeletePlaylistTimer) {
      clearTimeout(confirmDeletePlaylistTimer)
      confirmDeletePlaylistTimer = null
    }
  }
)

function seekToLyricLine(lineIdx: number) {
  const timed = player.lyrics?.timedLines ?? []
  if (!timed.length) return
  const targetSec = getLyricLineSeekSecs(player.lyrics, lineIdx, player.durationSecs)
  player.seekTo(targetSec)
}

async function handleSearchSubmit(query: string) {
  const q = query.trim()
  if (!q) {
    isSearchActive.value = false
    return
  }
  searchQuery.value = q
  isSearchActive.value = true
  showLyricsMainView.value = false
  await player.searchMusic(q)
}

async function handleSearchArtistClick(artistName: string) {
  const clean = artistName.trim()
  if (!isValidArtistName(clean)) return
  searchQuery.value = clean
  isSearchActive.value = true
  showLyricsMainView.value = false
  await player.searchMusic(clean, 'all')
}

function handleClearSearch() {
  searchQuery.value = ''
  isSearchActive.value = false
}

async function selectHomeMood(mood: { id: HomeMoodId; labelKey: TranslationKey; query: string }) {
  activeHomeMood.value = mood.id
  showAllListenAgain.value = false
  if (!mood.query) {
    await player.loadHomeFeed()
  } else {
    const items = await player.queryTracks(mood.query)
    if (items.length > 0) {
      player.homeSections = [
        {
          title: `${t('home.listenAgain')} • ${t(mood.labelKey)}`,
          items: items.slice(0, 15),
        },
        ...player.homeSections.slice(1),
      ]
    }
  }
}

async function playMixCard(query: string, sourceLabel: string) {
  const results = await player.queryTracks(query)
  const tracks = results.length > 0 ? results : player.homeSections.flatMap((s) => s.items)
  if (tracks.length > 0) {
    await player.playTrackList(tracks, 0, sourceLabel)
  }
}

async function selectExploreCategory(category: ExploreCategoryId, query: string) {
  activeExploreCategory.value = category
  showAllExplore.value = false
  await player.loadExploreFeed(query)
}

async function handleMoodPillSearch(labelKey: TranslationKey, query: string) {
  searchQuery.value = t(labelKey)
  isSearchActive.value = true
  showLyricsMainView.value = false
  await player.searchMusic(query)
}

async function switchTab(tab: MainTab) {
  activeTab.value = tab
  isSearchActive.value = false
  showLyricsMainView.value = false

  if (tab === 'home' && player.homeSections.length === 0) {
    await player.loadHomeFeed()
  } else if (tab === 'library') {
    await player.loadUserPlaylists()
  } else if (tab === 'liked') {
    await player.loadLikedMusic()
  } else if (tab === 'explore' && player.exploreResults.length === 0) {
    await player.loadExploreFeed('New music releases')
  } else if (tab === 'stats') {
    await player.loadListeningStats(player.statsPeriod)
  }
}

function toggleHomeShelfExpanded(sIdx: number) {
  expandedHomeShelves.value = {
    ...expandedHomeShelves.value,
    [sIdx]: !expandedHomeShelves.value[sIdx],
  }
}

function handlePlaySingleWithRadio(track: TrackItem) {
  player.playTrackWithRadio(track)
}

function handlePlayFromList(tracks: TrackItem[], index: number, sourceLabel?: string) {
  player.playTrackList(tracks, index, sourceLabel)
}

async function handleSelectPlaylist(pl: PlaylistItem) {
  const loadPromise = player.loadPlaylistTracks(pl)
  await nextTick()
  selectedPlaylistSectionRef.value?.scrollIntoView({ behavior: 'smooth', block: 'start' })
  await loadPromise
  await nextTick()
  selectedPlaylistSectionRef.value?.scrollIntoView({ behavior: 'smooth', block: 'start' })
}

async function handlePlayPlaylistImmediate(pl: PlaylistItem) {
  await player.loadPlaylistTracks(pl)
  if (player.selectedPlaylistTracks.length > 0) {
    await player.playTrackList(player.selectedPlaylistTracks, 0, pl.title)
  }
}

async function handleSelectLocalLibraryCollection(id: string, title: string, tracks: TrackItem[]) {
  player.selectedPlaylistId = id
  player.selectedPlaylistTitle = title
  player.selectedPlaylistTracks = tracks
  await nextTick()
  selectedPlaylistSectionRef.value?.scrollIntoView({ behavior: 'smooth', block: 'start' })
}

async function handleDeleteSelectedLocalPlaylist() {
  if (!isSelectedLocalPlaylist.value) return
  if (!confirmingDeletePlaylist.value) {
    confirmingDeletePlaylist.value = true
    if (confirmDeletePlaylistTimer) clearTimeout(confirmDeletePlaylistTimer)
    confirmDeletePlaylistTimer = setTimeout(() => {
      confirmingDeletePlaylist.value = false
      confirmDeletePlaylistTimer = null
    }, 5000)
    return
  }

  if (confirmDeletePlaylistTimer) {
    clearTimeout(confirmDeletePlaylistTimer)
    confirmDeletePlaylistTimer = null
  }
  confirmingDeletePlaylist.value = false
  await player.deleteLocalPlaylist(player.selectedPlaylistId)
}

async function handleShufflePlayList(tracks: TrackItem[], sourceLabel?: string) {
  if (!tracks.length) return
  const startIdx = Math.floor(Math.random() * tracks.length)
  await player.playTrackList(tracks, startIdx, sourceLabel)
  await player.shuffleQueue()
}

function handleOpenLyricsView() {
  if (!player.videoId) return
  showLyricsMainView.value = !showLyricsMainView.value
  if (showLyricsMainView.value) {
    player.setRightPanelTab('lyrics')
  }
}

function handlePlayCustomYoutube() {
  const trimmed = youtubeInputUrl.value.trim()
  if (!trimmed) return
  player.playYoutubeVideo(trimmed)
  youtubeInputUrl.value = ''
  showCustomStreamModal.value = false
}

function handleOpenCurrentTrackMenu(event: MouseEvent) {
  if (!currentTrackItem.value) return
  player.openContextMenu(currentTrackItem.value, event.clientX, event.clientY)
}

function toggleFullscreenSleepMenu(anchor: 'top' | 'bottom') {
  fullscreenSleepAnchor.value = fullscreenSleepAnchor.value === anchor ? null : anchor
}

function handleSelectFullscreenSleepTimer(minutes: number | null) {
  fullscreenSleepAnchor.value = null
  player.setSleepTimer(minutes)
}

function toggleMute() {
  if (player.volume > 0) {
    previousVolume.value = player.volume
    player.setVolume(0)
  } else {
    player.setVolume(previousVolume.value || 0.8)
  }
}

const isFullscreenSeeking = ref(false)
const fullscreenSeekPreview = ref(0)
const displayedFullscreenPos = computed(() =>
  isFullscreenSeeking.value ? fullscreenSeekPreview.value : player.positionSecs
)

function handleFullscreenSeekStart() {
  isFullscreenSeeking.value = true
  fullscreenSeekPreview.value = player.positionSecs
}

function handleFullscreenSeekInput(event: Event) {
  const target = event.target as HTMLInputElement
  isFullscreenSeeking.value = true
  fullscreenSeekPreview.value = parseFloat(target.value)
}

function handleFullscreenSeekCommit(event: Event) {
  const target = event.target as HTMLInputElement
  isFullscreenSeeking.value = false
  player.seekTo(parseFloat(target.value))
}

let fullscreenVolumeDebounceTimer: ReturnType<typeof setTimeout> | null = null
function handleFullscreenVolume(event: Event) {
  const target = event.target as HTMLInputElement
  const val = parseFloat(target.value)
  player.volume = val
  if (fullscreenVolumeDebounceTimer) clearTimeout(fullscreenVolumeDebounceTimer)
  fullscreenVolumeDebounceTimer = setTimeout(() => {
    fullscreenVolumeDebounceTimer = null
    player.setVolume(val)
  }, 40)
}

function handleKeydown(event: KeyboardEvent) {
  // Always handle Escape in strict overlay priority order
  if (event.key === 'Escape') {
    if (player.contextMenu.open) {
      event.preventDefault()
      player.closeContextMenu()
      return
    }
    if (player.playlistModal.open) {
      event.preventDefault()
      player.closePlaylistModal()
      return
    }
    if (showAuthModal.value) {
      event.preventDefault()
      showAuthModal.value = false
      return
    }
    if (showCustomStreamModal.value) {
      event.preventDefault()
      showCustomStreamModal.value = false
      return
    }
    if (fullscreenSleepAnchor.value) {
      event.preventDefault()
      fullscreenSleepAnchor.value = null
      return
    }
    if (player.isFullscreenPlayer) {
      event.preventDefault()
      player.isFullscreenPlayer = false
      return
    }
    if (player.rightPanelOpen) {
      event.preventDefault()
      player.rightPanelOpen = false
      return
    }
    return
  }

  // Ignore shortcuts while typing in inputs or when modifier keys are pressed
  const target = event.target as HTMLElement | null
  if (
    target &&
    (target.tagName === 'INPUT' ||
      target.tagName === 'TEXTAREA' ||
      target.tagName === 'SELECT' ||
      target.isContentEditable)
  ) {
    return
  }
  if (event.ctrlKey || event.metaKey || event.altKey) {
    return
  }

  if (event.code === 'Space' || event.key === ' ') {
    event.preventDefault()
    if (player.videoId) {
      player.togglePlay()
    }
  } else if (event.key === 'ArrowLeft') {
    event.preventDefault()
    if (player.videoId) {
      player.seekTo(Math.max(0, player.positionSecs - 5))
    }
  } else if (event.key === 'ArrowRight') {
    event.preventDefault()
    if (player.videoId) {
      const maxSecs = player.durationSecs > 0 ? player.durationSecs : player.positionSecs + 5
      player.seekTo(Math.min(maxSecs, player.positionSecs + 5))
    }
  } else if (event.key === 'ArrowUp') {
    event.preventDefault()
    player.setVolume(Math.min(1, Number((player.volume + 0.05).toFixed(2))))
  } else if (event.key === 'ArrowDown') {
    event.preventDefault()
    player.setVolume(Math.max(0, Number((player.volume - 0.05).toFixed(2))))
  } else if (event.key === 'm' || event.key === 'M') {
    event.preventDefault()
    toggleMute()
  } else if (event.key === '/') {
    event.preventDefault()
    if (player.isFullscreenPlayer) {
      player.isFullscreenPlayer = false
    }
    headerBarRef.value?.focusSearch()
  }
}

onMounted(() => {
  player.initStore()
  if (typeof window !== 'undefined') {
    window.addEventListener('keydown', handleKeydown)
  }
})

onUnmounted(() => {
  if (fullscreenVolumeDebounceTimer) {
    clearTimeout(fullscreenVolumeDebounceTimer)
    fullscreenVolumeDebounceTimer = null
  }
  if (confirmDeletePlaylistTimer) {
    clearTimeout(confirmDeletePlaylistTimer)
    confirmDeletePlaylistTimer = null
  }
  if (typeof window !== 'undefined') {
    window.removeEventListener('keydown', handleKeydown)
  }
  player.cleanupStore()
})
</script>

<template>
  <div
    class="relative flex flex-col h-screen w-screen overflow-hidden bg-[#F7F6FA] dark:bg-[#12101B] text-[#1A162B] dark:text-[#F4F2FA] transition-colors duration-250"
  >
    <!-- Soft Ambient Pastel Radial Glows at Top -->
    <div
      class="pointer-events-none fixed inset-x-0 top-0 h-72 bg-[radial-gradient(ellipse_at_top_left,_rgba(217,194,255,0.35),_transparent_60%),radial-gradient(ellipse_at_top_right,_rgba(250,208,196,0.28),_transparent_60%)] dark:bg-[radial-gradient(ellipse_at_top_left,_rgba(139,110,255,0.12),_transparent_60%),radial-gradient(ellipse_at_top_right,_rgba(244,162,184,0.08),_transparent_60%)] z-0"
    ></div>

    <!-- Top Unified Header Bar -->
    <HeaderBar
      ref="headerBarRef"
      :active-tab="activeTab"
      :search-query="searchQuery"
      :is-search-active="isSearchActive"
      @change-tab="switchTab"
      @search="handleSearchSubmit"
      @clear-search="handleClearSearch"
      @open-auth="showAuthModal = true"
    />

    <!-- Main Workspace: Content Area + Optional Right Panel (Up Next / Lyrics / Related) -->
    <div class="relative z-10 flex flex-1 overflow-hidden">
      <!-- Scrollable Main View -->
      <main class="flex-1 overflow-y-auto px-4 sm:px-6 lg:px-8 pt-6 pb-28">
        <div class="max-w-6xl mx-auto space-y-8">
          <!-- ==================== DEDICATED SPLIT LYRICS VIEW ==================== -->
          <template v-if="showLyricsMainView">
            <section class="pt-2">
              <div class="grid grid-cols-1 lg:grid-cols-12 gap-8 items-start">
                <!-- Left Column: Large Cover + Track Info + Like & Back Buttons -->
                <div class="lg:col-span-5 flex flex-col items-center lg:items-start">
                  <div
                    :class="[
                      'w-64 h-64 sm:w-72 sm:h-72 rounded-3xl overflow-hidden shadow-xl bg-gradient-to-br border border-[rgba(120,100,180,0.14)] dark:border-white/10 flex items-center justify-center',
                      getPastelGradient(player.videoId + player.currentTrackTitle),
                    ]"
                  >
                    <img
                      v-if="player.currentThumbnailUrl && !player.lowRamNoImages"
                      :src="player.currentThumbnailUrl"
                      :alt="player.currentTrackTitle"
                      loading="lazy"
                      decoding="async"
                      class="w-full h-full object-cover"
                    />
                    <Music2 v-else-if="!player.videoId" class="w-12 h-12 text-[#6E6885]/60" />
                  </div>

                  <div class="mt-5 text-center lg:text-left">
                    <h1 class="text-2xl sm:text-3xl font-bold tracking-tight">
                      {{ player.currentTrackTitle || t('player.noSongSelected') }}
                    </h1>
                    <p class="text-xs sm:text-sm text-[#6E6885] dark:text-[#9B94B2] mt-1">
                      {{ player.currentTrackArtist || t('common.unknownArtist')
                      }}{{ player.currentTrackAlbum ? ` • ${player.currentTrackAlbum}` : '' }}
                    </p>
                  </div>

                  <div class="mt-4 flex items-center gap-2.5 flex-wrap">
                    <button
                      type="button"
                      @click="player.toggleLikeTrack()"
                      :disabled="!player.videoId"
                      :class="[
                        'px-4 py-2 rounded-full text-xs font-semibold flex items-center gap-1.5 border transition-colors disabled:opacity-40',
                        player.isTrackLiked(player.videoId)
                          ? 'bg-[#EC4899]/15 border-[#EC4899]/35 text-[#EC4899] dark:text-[#F472B6]'
                          : 'bg-white dark:bg-[#1E1A2D] border-[rgba(120,100,180,0.14)] dark:border-white/10 text-[#1A162B] dark:text-[#F4F2FA]',
                      ]"
                    >
                      <Heart
                        :class="[
                          'w-3.5 h-3.5',
                          player.isTrackLiked(player.videoId) ? 'fill-current' : '',
                        ]"
                      />
                      <span>
                        {{
                          player.isTrackLiked(player.videoId)
                            ? t('menu.removeFromLiked')
                            : t('menu.like')
                        }}
                      </span>
                    </button>

                    <button
                      type="button"
                      @click="showLyricsMainView = false"
                      class="px-4 py-2 rounded-full text-xs font-semibold bg-white dark:bg-[#1E1A2D] border border-[rgba(120,100,180,0.14)] dark:border-white/10 text-[#6E6885] dark:text-[#9B94B2] hover:text-[#1A162B] dark:hover:text-white transition-colors"
                    >
                      {{ t('common.close') }}
                    </button>
                  </div>
                </div>

                <!-- Right Column: Tab Switcher + Synchronized Large Lyrics -->
                <div class="lg:col-span-7 space-y-5">
                  <div class="flex items-center justify-between flex-wrap gap-3">
                    <div
                      class="inline-flex items-center p-1 rounded-full bg-[#EDE9F5] dark:bg-[#1E1A2D] border border-[rgba(120,100,180,0.12)] dark:border-white/[0.07]"
                    >
                      <button
                        type="button"
                        @click="
                          () => {
                            showLyricsMainView = false
                            player.openRightPanel('queue')
                          }
                        "
                        class="px-3.5 py-1.5 rounded-full text-xs font-semibold text-[#6E6885] dark:text-[#9B94B2] hover:text-[#1A162B] dark:hover:text-white"
                      >
                        {{ t('queue.upNext') }}
                      </button>
                      <button
                        type="button"
                        class="px-3.5 py-1.5 rounded-full text-xs font-semibold bg-white dark:bg-[#2C2640] text-[#1A162B] dark:text-[#F4F2FA] shadow-sm"
                      >
                        {{ t('queue.lyrics') }}
                      </button>
                      <button
                        type="button"
                        @click="
                          () => {
                            showLyricsMainView = false
                            player.openRightPanel('related')
                          }
                        "
                        class="px-3.5 py-1.5 rounded-full text-xs font-semibold text-[#6E6885] dark:text-[#9B94B2] hover:text-[#1A162B] dark:hover:text-white"
                      >
                        {{ t('queue.related') }}
                      </button>
                    </div>

                    <span
                      :class="[
                        'inline-flex items-center gap-1.5 px-2.5 py-1 rounded-full text-[11px] font-medium',
                        player.lyrics?.isSynced
                          ? 'bg-[#22C55E]/15 text-[#15803D] dark:text-[#4ADE80]'
                          : 'bg-[#EDE9F5] dark:bg-[#1E1A2D] text-[#6E6885] dark:text-[#9B94B2]',
                      ]"
                    >
                      {{
                        player.isLoadingLyrics
                          ? t('lyrics.loading')
                          : player.lyrics?.sourceLabel || t('lyrics.unavailable')
                      }}
                    </span>
                  </div>

                  <div
                    v-if="player.isLoadingLyrics"
                    class="py-16 flex items-center gap-3 text-[#6E6885] dark:text-[#9B94B2]"
                  >
                    <Loader2 class="w-5 h-5 animate-spin text-[#7C5CFC]" />
                    <span class="text-sm">{{ t('lyrics.loading') }}</span>
                  </div>

                  <div
                    v-else-if="!(player.lyrics?.timedLines?.length)"
                    class="py-16 text-sm text-[#6E6885] dark:text-[#9B94B2]"
                  >
                    {{ t('lyrics.unavailable') }}
                  </div>

                  <div v-else class="space-y-4 py-2 max-h-[60vh] overflow-y-auto pr-2">
                    <p
                      v-if="player.lyrics?.isSynced"
                      class="text-[11px] font-medium text-[#6E6885]/70 dark:text-[#9B94B2]/60"
                    >
                      {{ t('lyrics.seekHint') }}
                    </p>
                    <p
                      v-for="(line, idx) in player.lyrics?.timedLines || []"
                      :key="idx"
                      :ref="(el) => setLyricLineRef(el, idx)"
                      @click="seekToLyricLine(idx)"
                      :class="[
                        'group flex items-baseline gap-3 cursor-pointer transition-all duration-300 leading-snug',
                        idx === activeLyricIndex
                          ? 'text-xl sm:text-2xl font-bold text-[#1A162B] dark:text-[#F4F2FA]'
                          : idx === activeLyricIndex + 1
                            ? 'text-base sm:text-lg font-medium text-[#6E6885] dark:text-[#9B94B2]'
                            : idx < activeLyricIndex
                              ? 'text-sm sm:text-base font-medium text-[#6E6885]/50 dark:text-[#9B94B2]/40 hover:text-[#1A162B] dark:hover:text-white'
                              : 'text-sm sm:text-base font-medium text-[#6E6885]/65 dark:text-[#9B94B2]/55 hover:text-[#1A162B] dark:hover:text-white',
                      ]"
                    >
                      <span
                        v-if="line.timeSecs !== null"
                        class="text-[11px] font-normal tabular-nums text-[#6E6885]/60 dark:text-[#9B94B2]/50 opacity-0 group-hover:opacity-100 transition-opacity shrink-0"
                      >
                        {{ formatTime(line.timeSecs) }}
                      </span>
                      <span>{{ line.text }}</span>
                    </p>
                  </div>
                </div>
              </div>
            </section>
          </template>

          <!-- ==================== SEARCH RESULTS ==================== -->
          <template v-else-if="isSearchActive">
            <!-- Search Filter Pills -->
            <div class="flex items-center justify-between flex-wrap gap-3">
              <div class="flex items-center gap-2 flex-wrap">
                <button
                  v-for="filter in searchFilterOptions"
                  :key="filter.id"
                  type="button"
                  @click="
                    searchQuery.trim()
                      ? player.searchMusic(searchQuery, filter.id)
                      : (player.searchFilter = filter.id)
                  "
                  :class="[
                    'px-4 py-1.5 rounded-full text-xs font-semibold transition-all',
                    player.searchFilter === filter.id
                      ? 'bg-[#1A162B] text-white dark:bg-[#F4F2FA] dark:text-[#12101B] shadow-sm'
                      : 'bg-white dark:bg-[#1E1A2D] text-[#6E6885] dark:text-[#9B94B2] border border-[rgba(120,100,180,0.12)] dark:border-white/[0.07] hover:text-[#1A162B] dark:hover:text-white',
                  ]"
                >
                  {{ t(filter.labelKey) }}
                </button>
              </div>

              <span v-if="searchQuery" class="text-xs font-medium text-[#6E6885] dark:text-[#9B94B2]">
                {{ t('search.resultsFor', { query: searchQuery }) }}
              </span>
            </div>

            <div
              v-if="player.isFetchingContent"
              class="py-16 flex items-center justify-center gap-3 text-[#6E6885] dark:text-[#9B94B2]"
            >
              <Loader2 class="w-5 h-5 animate-spin text-[#7C5CFC]" />
              <span class="text-sm">{{ t('search.searching') }}</span>
            </div>

            <div
              v-else-if="displayedSearchResults.length === 0"
              class="py-16 text-center rounded-3xl bg-white/80 dark:bg-[#1E1A2D]/80 border border-[rgba(120,100,180,0.12)] dark:border-white/[0.07] px-6 space-y-2"
            >
              <p class="text-sm font-semibold text-[#1A162B] dark:text-[#F4F2FA]">
                {{ t('search.noResults', { query: searchQuery }) }}
              </p>
            </div>

            <template v-else>
              <!-- 2-Column Top Layout: Top Result (Left) + Songs (Right) -->
              <div class="grid grid-cols-1 lg:grid-cols-12 gap-6 items-start">
                <!-- Left Column: Top Result -->
                <div v-if="topSearchResult" class="lg:col-span-5 space-y-3">
                  <h2 class="text-sm font-bold tracking-tight">
                    {{ t('search.resultsFor', { query: searchQuery || topSearchResult.title }) }}
                  </h2>
                  <div
                    @contextmenu.prevent="
                      player.openContextMenu(topSearchResult, $event.clientX, $event.clientY)
                    "
                    class="p-5 rounded-3xl bg-white dark:bg-[#1E1A2D] border border-[rgba(120,100,180,0.12)] dark:border-white/[0.07] shadow-sm space-y-4"
                  >
                    <div
                      :class="[
                        'w-24 h-24 rounded-2xl overflow-hidden shadow-sm bg-gradient-to-br',
                        getPastelGradient(topSearchResult.video_id + topSearchResult.title),
                      ]"
                    >
                      <img
                        v-if="topSearchResult.thumbnail_url && !player.lowRamNoImages"
                        :src="topSearchResult.thumbnail_url"
                        :alt="topSearchResult.title"
                        loading="lazy"
                        decoding="async"
                        class="w-full h-full object-cover"
                      />
                    </div>

                    <div class="min-w-0">
                      <h3 class="text-xl font-bold tracking-tight truncate">
                        {{ topSearchResult.title }}
                      </h3>
                      <p class="text-xs text-[#6E6885] dark:text-[#9B94B2] mt-1 truncate">
                        {{ topSearchResult.artist || t('common.unknownArtist')
                        }}{{ topSearchResult.album ? ` • ${topSearchResult.album}` : '' }}
                      </p>
                    </div>

                    <div class="flex items-center gap-2.5 pt-1 flex-wrap">
                      <button
                        type="button"
                        @click="handlePlaySingleWithRadio(topSearchResult)"
                        class="px-4 py-2 rounded-full bg-[#7C5CFC] hover:bg-[#6D4AFF] text-white text-xs font-semibold flex items-center gap-1.5 shadow-sm transition-colors"
                      >
                        <Play class="w-3.5 h-3.5 fill-current" />
                        <span>{{ t('player.play') }}</span>
                      </button>

                      <button
                        type="button"
                        @click="player.startRadioFromTrack(topSearchResult)"
                        class="px-4 py-2 rounded-full bg-[#F2EFF9] dark:bg-[#252038] hover:bg-[#E6E0F5] dark:hover:bg-[#2F2946] text-[#1A162B] dark:text-[#F4F2FA] text-xs font-semibold transition-colors"
                      >
                        {{ t('queue.startRadio') }}
                      </button>

                      <button
                        type="button"
                        @click="
                          player.openContextMenu(topSearchResult, $event.clientX, $event.clientY)
                        "
                        :title="t('menu.moreOptions')"
                        :aria-label="t('menu.moreOptions')"
                        class="p-2 rounded-full bg-[#F2EFF9] dark:bg-[#252038] hover:bg-[#E6E0F5] dark:hover:bg-[#2F2946] text-[#6E6885] dark:text-[#9B94B2] hover:text-[#1A162B] dark:hover:text-white transition-colors"
                      >
                        <MoreHorizontal class="w-4 h-4" />
                      </button>
                    </div>
                  </div>
                </div>

                <!-- Right Column: Songs -->
                <div class="lg:col-span-7 space-y-3">
                  <h2 class="text-sm font-bold tracking-tight">{{ t('search.filterSongs') }}</h2>
                  <div
                    class="rounded-3xl bg-white/80 dark:bg-[#1E1A2D]/80 border border-[rgba(120,100,180,0.12)] dark:border-white/[0.07] p-2 divide-y divide-[rgba(120,100,180,0.08)] dark:divide-white/[0.05]"
                  >
                    <TrackCard
                      v-for="(track, idx) in displayedSearchResults.slice(0, 4)"
                      :key="track.video_id + '-top-' + idx"
                      :track="track"
                      mode="row"
                      @play="handlePlaySingleWithRadio(track)"
                    />
                  </div>
                </div>
              </div>

              <!-- Real Artists Circular Avatars Row (only shown if artists exist in results) -->
              <section v-if="searchArtists.length > 0" class="space-y-3">
                <h2 class="text-sm font-bold tracking-tight">{{ t('search.filterArtists') }}</h2>
                <div class="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 gap-4">
                  <button
                    v-for="artist in searchArtists"
                    :key="artist.name"
                    type="button"
                    @click="handleSearchArtistClick(artist.name)"
                    class="group flex flex-col items-center gap-2.5 p-2 rounded-2xl hover:bg-white/60 dark:hover:bg-[#1E1A2D]/60 transition-colors"
                  >
                    <div
                      :class="[
                        'w-24 h-24 sm:w-28 sm:h-28 rounded-full overflow-hidden bg-gradient-to-br shadow-sm group-hover:scale-105 transition-transform border border-[rgba(120,100,180,0.12)] dark:border-white/[0.08] flex items-center justify-center',
                        artist.gradient,
                      ]"
                    >
                      <img
                        v-if="artist.thumbnail_url && !player.lowRamNoImages"
                        :src="artist.thumbnail_url"
                        :alt="artist.name"
                        loading="lazy"
                        decoding="async"
                        class="w-full h-full object-cover"
                      />
                    </div>
                    <span class="text-xs font-semibold text-center truncate w-full">
                      {{ artist.name }}
                    </span>
                  </button>
                </div>
              </section>

              <!-- Remaining Search Results -->
              <section v-if="displayedSearchResults.length > 4" class="space-y-3">
                <h2 class="text-sm font-bold tracking-tight">{{ t('search.filterAll') }}</h2>
                <div
                  class="rounded-3xl bg-white/80 dark:bg-[#1E1A2D]/80 border border-[rgba(120,100,180,0.12)] dark:border-white/[0.07] p-2 divide-y divide-[rgba(120,100,180,0.08)] dark:divide-white/[0.05]"
                >
                  <TrackCard
                    v-for="(track, idx) in displayedSearchResults.slice(4)"
                    :key="track.video_id + '-more-' + idx"
                    :track="track"
                    mode="row"
                    :show-album="true"
                    @play="handlePlaySingleWithRadio(track)"
                  />
                </div>
              </section>
            </template>
          </template>

          <!-- ==================== STATS VIEW ==================== -->
          <StatsView v-else-if="activeTab === 'stats'" />

          <!-- ==================== HOME ==================== -->
          <template v-else-if="activeTab === 'home'">
            <!-- Greeting & Mood Pills -->
            <section class="space-y-4">
              <h1 class="text-2xl sm:text-3xl font-bold tracking-tight">
                {{ greetingText }}
              </h1>

              <div class="flex items-center gap-2 flex-wrap">
                <button
                  v-for="mood in homeMoods"
                  :key="mood.id"
                  type="button"
                  @click="selectHomeMood(mood)"
                  :class="[
                    'px-4 py-1.5 rounded-full text-xs font-semibold transition-all',
                    activeHomeMood === mood.id
                      ? 'bg-[#1A162B] text-white dark:bg-[#F4F2FA] dark:text-[#12101B] shadow-sm'
                      : mood.pillClass + ' hover:opacity-90',
                  ]"
                >
                  {{ t(mood.labelKey) }}
                </button>
              </div>
            </section>

            <!-- Empty Home Feed State -->
            <section
              v-if="listenAgainAllTracks.length === 0 && !player.isFetchingContent"
              class="rounded-3xl bg-white/80 dark:bg-[#1E1A2D]/80 border border-[rgba(120,100,180,0.12)] dark:border-white/[0.07] p-8 sm:p-10 text-center flex flex-col items-center gap-3"
            >
              <h2 class="text-base font-bold">{{ t('home.emptyFeed') }}</h2>
              <p class="text-xs text-[#6E6885] dark:text-[#9B94B2] max-w-md">
                {{ t('home.emptyFeedHint') }}
              </p>
              <button
                type="button"
                @click="player.loadHomeFeed()"
                class="mt-1 inline-flex items-center gap-1.5 px-4 py-2 rounded-full bg-[#7C5CFC] hover:bg-[#6D4AFF] text-white text-xs font-semibold shadow-sm transition-colors"
              >
                <RefreshCw class="w-3.5 h-3.5" />
                <span>{{ t('home.refresh') }}</span>
              </button>
            </section>

            <!-- Section: Listen Again -->
            <section v-else class="space-y-3.5">
              <div class="flex items-center justify-between gap-2">
                <h2 class="text-base font-bold tracking-tight">{{ t('home.listenAgain') }}</h2>
                <button
                  v-if="listenAgainAllTracks.length > 5"
                  type="button"
                  @click="showAllListenAgain = !showAllListenAgain"
                  class="text-xs font-medium text-[#6E6885] dark:text-[#9B94B2] hover:text-[#1A162B] dark:hover:text-white transition-colors"
                >
                  {{ showAllListenAgain ? t('home.showLess') : t('home.showAll') }}
                </button>
              </div>

              <div class="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 gap-4">
                <TrackCard
                  v-for="(track, idx) in listenAgainTracks"
                  :key="track.video_id + '-listen-' + idx"
                  :track="track"
                  mode="card"
                  @play="handlePlaySingleWithRadio(track)"
                />
              </div>
            </section>

            <!-- Section: Quick Picks / Mixes & Radios -->
            <section class="space-y-3.5">
              <h2 class="text-base font-bold tracking-tight">{{ t('home.quickPicks') }}</h2>

              <div class="grid grid-cols-1 md:grid-cols-3 gap-4">
                <!-- Card 1: Gaming Mix -->
                <div
                  @click="playMixCard('Synthwave Gaming', t('home.moodGaming'))"
                  class="group rounded-2xl p-5 h-28 flex flex-col justify-between cursor-pointer transition-all hover:-translate-y-0.5 hover:shadow-md bg-gradient-to-br from-[#E2D4FF] via-[#D8DCFF] to-[#C8D9FF] dark:from-[#2C2152] dark:via-[#26254A] dark:to-[#202944] border border-[rgba(120,100,180,0.14)] dark:border-white/[0.08]"
                >
                  <span
                    class="text-[10px] font-bold uppercase tracking-widest text-[#6D4AFF] dark:text-[#B497FF]"
                  >
                    {{ t('home.moodGaming') }}
                  </span>
                  <div class="flex items-center justify-between gap-2">
                    <h3 class="text-base sm:text-lg font-bold text-[#1A162B] dark:text-[#F4F2FA] truncate">
                      Synthwave Gaming
                    </h3>
                    <div
                      class="w-8 h-8 rounded-full bg-white/80 dark:bg-white/10 flex items-center justify-center opacity-0 group-hover:opacity-100 transition-opacity shrink-0"
                    >
                      <Play class="w-3.5 h-3.5 fill-current ml-0.5" />
                    </div>
                  </div>
                </div>

                <!-- Card 2: Deep Focus Mix -->
                <div
                  @click="playMixCard('Lofi Deep Focus', t('home.moodFocus'))"
                  class="group rounded-2xl p-5 h-28 flex flex-col justify-between cursor-pointer transition-all hover:-translate-y-0.5 hover:shadow-md bg-gradient-to-br from-[#CEF5E6] via-[#D9F3E8] to-[#E2F5DC] dark:from-[#1B3A34] dark:via-[#1E352F] dark:to-[#223429] border border-[rgba(120,100,180,0.14)] dark:border-white/[0.08]"
                >
                  <span
                    class="text-[10px] font-bold uppercase tracking-widest text-[#147A56] dark:text-[#6EE7B7]"
                  >
                    {{ t('home.moodFocus') }}
                  </span>
                  <div class="flex items-center justify-between gap-2">
                    <h3 class="text-base sm:text-lg font-bold text-[#1A162B] dark:text-[#F4F2FA] truncate">
                      Deep Focus Lo-Fi
                    </h3>
                    <div
                      class="w-8 h-8 rounded-full bg-white/80 dark:bg-white/10 flex items-center justify-center opacity-0 group-hover:opacity-100 transition-opacity shrink-0"
                    >
                      <Play class="w-3.5 h-3.5 fill-current ml-0.5" />
                    </div>
                  </div>
                </div>

                <!-- Card 3: Song Radio based on current track or Energize Mix -->
                <div
                  @click="
                    player.videoId
                      ? player.startRadioFromTrack()
                      : playMixCard('Upbeat Electronic Chill Mix', t('home.moodEnergy'))
                  "
                  class="group rounded-2xl p-5 h-28 flex flex-col justify-between cursor-pointer transition-all hover:-translate-y-0.5 hover:shadow-md bg-gradient-to-br from-[#FDE2CE] via-[#FCE8D8] to-[#F9EED8] dark:from-[#3C2824] dark:via-[#362724] dark:to-[#332A22] border border-[rgba(120,100,180,0.14)] dark:border-white/[0.08]"
                >
                  <span
                    class="text-[10px] font-bold uppercase tracking-widest text-[#B85418] dark:text-[#FDBA74]"
                  >
                    {{ player.videoId ? t('queue.startRadio') : t('home.moodEnergy') }}
                  </span>
                  <div class="flex items-center justify-between gap-2">
                    <h3 class="text-base sm:text-lg font-bold text-[#1A162B] dark:text-[#F4F2FA] truncate">
                      {{
                        player.currentTrackArtist
                          ? t('related.similarTo', { artist: player.currentTrackArtist })
                          : t('home.moodEnergy')
                      }}
                    </h3>
                    <div
                      class="w-8 h-8 rounded-full bg-white/80 dark:bg-white/10 flex items-center justify-center opacity-0 group-hover:opacity-100 transition-opacity shrink-0"
                    >
                      <Play class="w-3.5 h-3.5 fill-current ml-0.5" />
                    </div>
                  </div>
                </div>
              </div>
            </section>

            <!-- Additional Innertube Home Shelves -->
            <section
              v-for="(section, sIdx) in player.homeSections.slice(1)"
              :key="'home-sec-' + sIdx"
              class="space-y-3.5"
            >
              <div class="flex items-center justify-between gap-2">
                <h2 class="text-base font-bold tracking-tight truncate">{{ section.title }}</h2>
                <button
                  v-if="section.items.length > 5"
                  type="button"
                  @click="toggleHomeShelfExpanded(sIdx)"
                  class="text-xs font-medium text-[#6E6885] dark:text-[#9B94B2] hover:text-[#1A162B] dark:hover:text-white transition-colors shrink-0"
                >
                  {{ expandedHomeShelves[sIdx] ? t('home.showLess') : t('home.showAll') }}
                </button>
              </div>

              <div class="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 gap-4">
                <TrackCard
                  v-for="(track, tIdx) in expandedHomeShelves[sIdx]
                    ? section.items
                    : section.items.slice(0, 5)"
                  :key="track.video_id + '-sec-' + sIdx + '-' + tIdx"
                  :track="track"
                  mode="card"
                  @play="handlePlaySingleWithRadio(track)"
                />
              </div>
            </section>
          </template>

          <!-- ==================== EXPLORE ==================== -->
          <template v-else-if="activeTab === 'explore'">
            <section class="space-y-5">
              <h1 class="text-2xl sm:text-3xl font-bold tracking-tight">
                {{ t('explore.title') }}
              </h1>

              <!-- 3 Top Highlight Cards -->
              <div class="grid grid-cols-1 md:grid-cols-3 gap-4">
                <button
                  type="button"
                  @click="selectExploreCategory('newReleases', 'New Music Releases')"
                  class="group p-5 rounded-2xl text-left flex items-center justify-between bg-[#EAE2FF] dark:bg-[#272042] border border-[rgba(120,100,180,0.14)] dark:border-white/[0.08] hover:-translate-y-0.5 transition-all"
                >
                  <div>
                    <h3 class="text-sm sm:text-base font-bold text-[#1A162B] dark:text-[#F4F2FA]">
                      {{ t('explore.newReleases') }}
                    </h3>
                    <p class="text-xs text-[#6E6885] dark:text-[#9B94B2] mt-0.5">
                      {{ t('library.albums') }} & {{ t('library.songs') }}
                    </p>
                  </div>
                  <ChevronRight
                    class="w-4 h-4 text-[#6E6885] dark:text-[#9B94B2] group-hover:translate-x-0.5 transition-transform"
                  />
                </button>

                <button
                  type="button"
                  @click="selectExploreCategory('charts', 'Top Hits Global Charts')"
                  class="group p-5 rounded-2xl text-left flex items-center justify-between bg-[#FCE8D8] dark:bg-[#362628] border border-[rgba(120,100,180,0.14)] dark:border-white/[0.08] hover:-translate-y-0.5 transition-all"
                >
                  <div>
                    <h3 class="text-sm sm:text-base font-bold text-[#1A162B] dark:text-[#F4F2FA]">
                      {{ t('home.quickPicks') }}
                    </h3>
                    <p class="text-xs text-[#6E6885] dark:text-[#9B94B2] mt-0.5">
                      {{ t('explore.title') }}
                    </p>
                  </div>
                  <ChevronRight
                    class="w-4 h-4 text-[#6E6885] dark:text-[#9B94B2] group-hover:translate-x-0.5 transition-transform"
                  />
                </button>

                <button
                  type="button"
                  @click="selectExploreCategory('moods', 'Synthwave Electronic Indie')"
                  class="group p-5 rounded-2xl text-left flex items-center justify-between bg-[#DCF5EC] dark:bg-[#1D3331] border border-[rgba(120,100,180,0.14)] dark:border-white/[0.08] hover:-translate-y-0.5 transition-all"
                >
                  <div>
                    <h3 class="text-sm sm:text-base font-bold text-[#1A162B] dark:text-[#F4F2FA]">
                      {{ t('explore.moodsAndGenres') }}
                    </h3>
                    <p class="text-xs text-[#6E6885] dark:text-[#9B94B2] mt-0.5">
                      {{ t('home.moodRelax') }} • {{ t('home.moodFocus') }} • {{ t('home.moodGaming') }}
                    </p>
                  </div>
                  <ChevronRight
                    class="w-4 h-4 text-[#6E6885] dark:text-[#9B94B2] group-hover:translate-x-0.5 transition-transform"
                  />
                </button>
              </div>
            </section>

            <!-- Moods & Genres Colored Pills -->
            <section class="space-y-3.5">
              <h2 class="text-base font-bold tracking-tight">{{ t('explore.moodsAndGenres') }}</h2>
              <div class="flex items-center gap-2.5 flex-wrap">
                <button
                  v-for="pill in exploreMoodPills"
                  :key="pill.id"
                  type="button"
                  @click="handleMoodPillSearch(pill.labelKey, pill.query)"
                  :class="[
                    'px-4 py-2 rounded-full text-xs font-semibold transition-transform hover:scale-105',
                    pill.bg,
                  ]"
                >
                  {{ t(pill.labelKey) }}
                </button>
              </div>
            </section>

            <!-- Active Explore Grid -->
            <section class="space-y-3.5">
              <div class="flex items-center justify-between gap-2">
                <h2 class="text-base font-bold tracking-tight">{{ activeExploreCategoryLabel }}</h2>
                <button
                  v-if="exploreAllTracks.length > 5"
                  type="button"
                  @click="showAllExplore = !showAllExplore"
                  class="text-xs font-medium text-[#6E6885] dark:text-[#9B94B2] hover:text-[#1A162B] dark:hover:text-white transition-colors"
                >
                  {{ showAllExplore ? t('home.showLess') : t('home.showAll') }}
                </button>
              </div>

              <div
                v-if="player.isFetchingContent"
                class="py-12 flex items-center justify-center gap-2.5 text-[#6E6885] dark:text-[#9B94B2]"
              >
                <Loader2 class="w-5 h-5 animate-spin text-[#7C5CFC]" />
                <span class="text-xs">{{ t('common.loading') }}</span>
              </div>

              <div v-else class="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 gap-4">
                <TrackCard
                  v-for="(track, idx) in exploreTracks"
                  :key="track.video_id + '-exp-' + idx"
                  :track="track"
                  mode="card"
                  @play="handlePlaySingleWithRadio(track)"
                />
              </div>
            </section>
          </template>

          <!-- ==================== LIBRARY ==================== -->
          <template v-else-if="activeTab === 'library'">
            <section class="space-y-4">
              <div class="flex items-center justify-between flex-wrap gap-3">
                <h1 class="text-2xl sm:text-3xl font-bold tracking-tight">
                  {{ t('library.title') }}
                </h1>

                <div class="flex items-center gap-2 flex-wrap">
                  <!-- Play URL / Video ID Trigger -->
                  <button
                    type="button"
                    @click="showCustomStreamModal = true"
                    class="px-3.5 py-1.5 rounded-full bg-white dark:bg-[#1E1A2D] border border-[rgba(120,100,180,0.14)] dark:border-white/[0.08] text-xs font-semibold text-[#1A162B] dark:text-[#F4F2FA] hover:border-[#7C5CFC]/40 hover:text-[#7C5CFC] dark:hover:text-[#B497FF] flex items-center gap-1.5 shadow-sm transition-colors"
                  >
                    <Link2 class="w-3.5 h-3.5" />
                    <span>{{ t('library.playUrl') }}</span>
                  </button>

                  <!-- Refresh Library -->
                  <button
                    type="button"
                    @click="player.loadUserPlaylists()"
                    class="px-3.5 py-1.5 rounded-full bg-white dark:bg-[#1E1A2D] border border-[rgba(120,100,180,0.14)] dark:border-white/[0.08] text-xs font-medium text-[#6E6885] dark:text-[#9B94B2] hover:text-[#1A162B] dark:hover:text-white flex items-center gap-1.5 shadow-sm transition-colors"
                  >
                    <span>{{ t('library.refresh') }}</span>
                    <RefreshCw
                      :class="['w-3 h-3', player.isFetchingContent ? 'animate-spin' : '']"
                    />
                  </button>
                </div>
              </div>

              <!-- Library Filter Pills -->
              <div class="flex items-center gap-2 flex-wrap">
                <button
                  v-for="tabItem in libraryFilterOptions"
                  :key="tabItem.id"
                  type="button"
                  @click="activeLibraryFilter = tabItem.id"
                  :class="[
                    'px-4 py-1.5 rounded-full text-xs font-semibold transition-all',
                    activeLibraryFilter === tabItem.id
                      ? 'bg-[#1A162B] text-white dark:bg-[#F4F2FA] dark:text-[#12101B]'
                      : 'bg-white dark:bg-[#1E1A2D] text-[#6E6885] dark:text-[#9B94B2] border border-[rgba(120,100,180,0.12)] dark:border-white/[0.07]',
                  ]"
                >
                  {{ t(tabItem.labelKey) }}
                </button>
              </div>
            </section>

            <!-- Playlists Grid -->
            <section
              v-if="activeLibraryFilter === 'playlists'"
              class="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 gap-4"
            >
              <!-- Card 1: Real "+ New playlist" Modal Trigger -->
              <div
                @click="player.openPlaylistModal(null)"
                class="group cursor-pointer flex flex-col"
              >
                <div
                  class="w-full aspect-square rounded-2xl mb-2.5 border-2 border-dashed border-[#C7BFE0] dark:border-white/15 bg-white/50 dark:bg-[#1E1A2D]/40 hover:border-[#7C5CFC] dark:hover:border-[#8B6EFF] flex items-center justify-center transition-colors"
                >
                  <Plus
                    class="w-7 h-7 text-[#6E6885] dark:text-[#9B94B2] group-hover:text-[#7C5CFC] dark:group-hover:text-[#B497FF] transition-colors"
                  />
                </div>
                <h3 class="font-semibold text-xs sm:text-[13px] truncate">
                  {{ t('library.newPlaylist') }}
                </h3>
                <p class="text-[11px] text-[#6E6885] dark:text-[#9B94B2] truncate mt-0.5">
                  {{ t('library.createPlaylist') }}
                </p>
              </div>

              <!-- Card 2: Liked Songs -->
              <div @click="switchTab('liked')" class="group cursor-pointer flex flex-col">
                <div
                  class="w-full aspect-square rounded-2xl mb-2.5 relative overflow-hidden bg-gradient-to-br from-[#D9C2FF] via-[#F2C6DE] to-[#FAD0C4] shadow-sm group-hover:shadow-md group-hover:-translate-y-0.5 transition-all border border-[rgba(120,100,180,0.12)] dark:border-white/[0.07]"
                >
                  <button
                    type="button"
                    @click.stop="handlePlayFromList(player.likedTracks, 0, t('library.likedSongs'))"
                    :title="t('library.playAll')"
                    class="absolute bottom-2.5 right-2.5 w-8 h-8 rounded-full bg-white/90 dark:bg-[#1E1A2D]/90 text-[#1A162B] dark:text-[#F4F2FA] flex items-center justify-center shadow-md group-hover:scale-110 transition-transform"
                  >
                    <Play class="w-3.5 h-3.5 fill-current ml-0.5" />
                  </button>
                </div>
                <h3 class="font-semibold text-xs sm:text-[13px] truncate">
                  {{ t('library.likedSongs') }}
                </h3>
                <p class="text-[11px] text-[#6E6885] dark:text-[#9B94B2] truncate mt-0.5">
                  {{ t('library.tracksCount', { n: player.likedTracks.length }) }}
                </p>
              </div>

              <!-- User Playlists Cards (Local & YouTube Music) -->
              <div
                v-for="(pl, pIdx) in player.userPlaylists"
                :key="pl.playlist_id + '-' + pIdx"
                @click="handleSelectPlaylist(pl)"
                class="group cursor-pointer flex flex-col"
              >
                <div
                  :class="[
                    'w-full aspect-square rounded-2xl mb-2.5 relative overflow-hidden bg-gradient-to-br shadow-sm group-hover:shadow-md group-hover:-translate-y-0.5 transition-all border',
                    player.selectedPlaylistId === pl.playlist_id
                      ? 'border-[#7C5CFC] ring-2 ring-[#7C5CFC]/35'
                      : 'border-[rgba(120,100,180,0.12)] dark:border-white/[0.07]',
                    getPastelGradient(pl.playlist_id + pl.title + pIdx),
                  ]"
                >
                  <img
                    v-if="pl.thumbnail_url && !player.lowRamNoImages"
                    :src="pl.thumbnail_url"
                    :alt="pl.title"
                    loading="lazy"
                    decoding="async"
                    class="w-full h-full object-cover group-hover:scale-105 transition-transform duration-500"
                  />
                  <!-- Storage Badge (Local / YTM) -->
                  <span
                    class="absolute top-2 left-2 inline-flex items-center gap-1 px-2 py-0.5 rounded-full text-[10px] font-semibold bg-black/50 text-white backdrop-blur-md"
                  >
                    <HardDrive v-if="pl.playlist_id.startsWith('LOCAL_')" class="w-2.5 h-2.5" />
                    <Cloud v-else class="w-2.5 h-2.5" />
                    <span>
                      {{
                        pl.playlist_id.startsWith('LOCAL_')
                          ? t('library.localBadge')
                          : t('library.ytmBadge')
                      }}
                    </span>
                  </span>
                  <button
                    type="button"
                    @click.stop="handlePlayPlaylistImmediate(pl)"
                    :title="t('library.playAll')"
                    class="absolute bottom-2.5 right-2.5 w-8 h-8 rounded-full bg-white/90 dark:bg-[#1E1A2D]/90 text-[#1A162B] dark:text-[#F4F2FA] flex items-center justify-center shadow-md group-hover:scale-110 transition-transform"
                  >
                    <Play class="w-3.5 h-3.5 fill-current ml-0.5" />
                  </button>
                </div>
                <h3 class="font-semibold text-xs sm:text-[13px] truncate" :title="pl.title">
                  {{ pl.title }}
                </h3>
                <p class="text-[11px] text-[#6E6885] dark:text-[#9B94B2] truncate mt-0.5">
                  {{ pl.track_count_text || pl.subtitle }}
                </p>
              </div>
            </section>

            <!-- Albums Grid -->
            <section
              v-else-if="activeLibraryFilter === 'albums'"
              class="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 gap-4"
            >
              <div
                v-for="(alb, aIdx) in libraryAlbums"
                :key="alb.id"
                @click="handleSelectLocalLibraryCollection(alb.id, alb.title, alb.tracks)"
                class="group cursor-pointer flex flex-col"
              >
                <div
                  :class="[
                    'w-full aspect-square rounded-2xl mb-2.5 relative overflow-hidden bg-gradient-to-br shadow-sm group-hover:shadow-md group-hover:-translate-y-0.5 transition-all border',
                    player.selectedPlaylistId === alb.id
                      ? 'border-[#7C5CFC] ring-2 ring-[#7C5CFC]/35'
                      : 'border-[rgba(120,100,180,0.12)] dark:border-white/[0.07]',
                    getPastelGradient(alb.id + aIdx),
                  ]"
                >
                  <img
                    v-if="alb.thumbnail_url && !player.lowRamNoImages"
                    :src="alb.thumbnail_url"
                    :alt="alb.title"
                    loading="lazy"
                    decoding="async"
                    class="w-full h-full object-cover group-hover:scale-105 transition-transform duration-500"
                  />
                  <button
                    type="button"
                    @click.stop="handlePlayFromList(alb.tracks, 0, alb.title)"
                    :title="t('library.playAll')"
                    class="absolute bottom-2.5 right-2.5 w-8 h-8 rounded-full bg-white/90 dark:bg-[#1E1A2D]/90 text-[#1A162B] dark:text-[#F4F2FA] flex items-center justify-center shadow-md group-hover:scale-110 transition-transform"
                  >
                    <Play class="w-3.5 h-3.5 fill-current ml-0.5" />
                  </button>
                </div>
                <h3 class="font-semibold text-xs sm:text-[13px] truncate">{{ alb.title }}</h3>
                <p class="text-[11px] text-[#6E6885] dark:text-[#9B94B2] truncate mt-0.5">
                  {{ alb.artist }} • {{ t('library.tracksCount', { n: alb.tracks.length }) }}
                </p>
              </div>
            </section>

            <!-- Artists Grid -->
            <section
              v-else-if="activeLibraryFilter === 'artists'"
              class="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 gap-4"
            >
              <div
                v-for="(art, artIdx) in libraryArtists"
                :key="art.id"
                @click="handleSelectLocalLibraryCollection(art.id, art.name, art.tracks)"
                class="group cursor-pointer flex flex-col items-center text-center"
              >
                <div
                  :class="[
                    'w-full aspect-square rounded-full mb-2.5 relative overflow-hidden bg-gradient-to-br shadow-sm group-hover:shadow-md group-hover:-translate-y-0.5 transition-all border',
                    player.selectedPlaylistId === art.id
                      ? 'border-[#7C5CFC] ring-2 ring-[#7C5CFC]/35'
                      : 'border-[rgba(120,100,180,0.12)] dark:border-white/[0.07]',
                    getPastelGradient(art.id + artIdx),
                  ]"
                >
                  <img
                    v-if="art.thumbnail_url && !player.lowRamNoImages"
                    :src="art.thumbnail_url"
                    :alt="art.name"
                    loading="lazy"
                    decoding="async"
                    class="w-full h-full object-cover group-hover:scale-105 transition-transform duration-500"
                  />
                  <button
                    type="button"
                    @click.stop="handlePlayFromList(art.tracks, 0, art.name)"
                    :title="t('library.playAll')"
                    class="absolute bottom-2.5 right-2.5 w-8 h-8 rounded-full bg-white/90 dark:bg-[#1E1A2D]/90 text-[#1A162B] dark:text-[#F4F2FA] flex items-center justify-center shadow-md group-hover:scale-110 transition-transform"
                  >
                    <Play class="w-3.5 h-3.5 fill-current ml-0.5" />
                  </button>
                </div>
                <h3 class="font-semibold text-xs sm:text-[13px] truncate w-full">{{ art.name }}</h3>
                <p class="text-[11px] text-[#6E6885] dark:text-[#9B94B2] truncate mt-0.5 w-full">
                  {{ t('library.tracksCount', { n: art.tracks.length }) }}
                </p>
              </div>
            </section>

            <!-- Songs List -->
            <section
              v-else
              class="rounded-3xl bg-white/80 dark:bg-[#1E1A2D]/80 border border-[rgba(120,100,180,0.12)] dark:border-white/[0.07] p-2 divide-y divide-[rgba(120,100,180,0.08)] dark:divide-white/[0.05]"
            >
              <TrackCard
                v-for="(track, idx) in libraryAllTracks"
                :key="track.video_id + '-lib-song-' + idx"
                :track="track"
                mode="row"
                :index="idx"
                :show-album="true"
                @play="handlePlayFromList(libraryAllTracks, idx, t('library.title'))"
              />
            </section>

            <!-- Selected Playlist / Album / Artist Tracks Section -->
            <section
              v-if="activeLibraryFilter !== 'songs' && player.selectedPlaylistId"
              ref="selectedPlaylistSectionRef"
              class="space-y-3 pt-4 scroll-mt-4"
            >
              <div class="flex items-center justify-between flex-wrap gap-3">
                <div class="flex items-center gap-2 min-w-0">
                  <h2 class="text-base font-bold truncate">
                    {{ player.selectedPlaylistTitle }}
                  </h2>
                  <span
                    v-if="isSelectedLocalPlaylist"
                    class="px-2 py-0.5 rounded-full text-[10px] font-semibold bg-[#7C5CFC]/15 text-[#7C5CFC] dark:text-[#C4B5FD] shrink-0"
                  >
                    {{ t('library.localBadge') }}
                  </span>
                </div>

                <div class="flex items-center gap-2 flex-wrap">
                  <button
                    v-if="isSelectedLocalPlaylist"
                    type="button"
                    @click="handleDeleteSelectedLocalPlaylist"
                    :class="[
                      'px-3.5 py-2 rounded-full text-xs font-semibold flex items-center gap-1.5 border transition-colors',
                      confirmingDeletePlaylist
                        ? 'bg-rose-500 text-white border-rose-500 shadow-sm'
                        : 'bg-white dark:bg-[#1E1A2D] border-[rgba(120,100,180,0.14)] dark:border-white/10 text-rose-600 dark:text-rose-300 hover:bg-rose-500/10',
                    ]"
                  >
                    <Trash2 class="w-3.5 h-3.5" />
                    <span>
                      {{
                        confirmingDeletePlaylist
                          ? t('library.confirmDeletePlaylist')
                          : t('library.deletePlaylist')
                      }}
                    </span>
                  </button>

                  <button
                    v-if="player.selectedPlaylistTracks.length > 0"
                    type="button"
                    @click="
                      handlePlayFromList(
                        player.selectedPlaylistTracks,
                        0,
                        player.selectedPlaylistTitle
                      )
                    "
                    class="px-4 py-2 rounded-full bg-[#7C5CFC] hover:bg-[#6D4AFF] text-white text-xs font-semibold flex items-center gap-1.5 shadow-sm transition-colors"
                  >
                    <Play class="w-3.5 h-3.5 fill-current" />
                    <span>{{ t('library.playAll') }}</span>
                  </button>
                </div>
              </div>

              <div
                v-if="player.isFetchingContent"
                class="py-10 flex items-center justify-center gap-2.5 text-[#6E6885] dark:text-[#9B94B2]"
              >
                <Loader2 class="w-5 h-5 animate-spin text-[#7C5CFC]" />
                <span class="text-xs">{{ t('common.loading') }}</span>
              </div>

              <div
                v-else-if="player.selectedPlaylistTracks.length === 0"
                class="rounded-3xl bg-white/80 dark:bg-[#1E1A2D]/80 border border-[rgba(120,100,180,0.12)] dark:border-white/[0.07] py-10 px-6 text-center text-xs text-[#6E6885] dark:text-[#9B94B2]"
              >
                {{ t('library.emptyPlaylist') }}
              </div>

              <div
                v-else
                class="rounded-3xl bg-white/80 dark:bg-[#1E1A2D]/80 border border-[rgba(120,100,180,0.12)] dark:border-white/[0.07] p-2 divide-y divide-[rgba(120,100,180,0.08)] dark:divide-white/[0.05]"
              >
                <TrackCard
                  v-for="(track, idx) in player.selectedPlaylistTracks"
                  :key="track.video_id + '-pl-' + idx"
                  :track="track"
                  mode="row"
                  :index="idx"
                  :show-album="true"
                  :removable="isSelectedLocalPlaylist"
                  @play="
                    handlePlayFromList(
                      player.selectedPlaylistTracks,
                      idx,
                      player.selectedPlaylistTitle
                    )
                  "
                  @remove="player.removeTrackFromPlaylist(player.selectedPlaylistId, track.video_id)"
                />
              </div>
            </section>
          </template>

          <!-- ==================== LIKED SONGS ==================== -->
          <template v-else-if="activeTab === 'liked'">
            <!-- Hero Banner in Pink / Lavender Pastel Gradient -->
            <section
              class="relative overflow-hidden rounded-3xl p-6 sm:p-8 bg-gradient-to-r from-[#EFE6FF] via-[#FCE7F3] to-[#FFE8DF] dark:from-[#261E3F] dark:via-[#311F38] dark:to-[#362332] border border-[rgba(120,100,180,0.14)] dark:border-white/[0.08] flex items-center justify-between gap-6"
            >
              <div class="space-y-2 z-10">
                <span
                  class="text-[10px] font-bold uppercase tracking-widest text-[#7C5CFC] dark:text-[#C4B5FD]"
                >
                  {{ t('library.title') }}
                </span>
                <h1 class="text-2xl sm:text-4xl font-bold tracking-tight">
                  {{ t('library.likedSongs') }}
                </h1>
                <p class="text-xs text-[#6E6885] dark:text-[#9B94B2]">
                  {{ t('library.tracksCount', { n: player.likedTracks.length }) }}
                </p>

                <div class="pt-3 flex items-center gap-3 flex-wrap">
                  <button
                    type="button"
                    @click="handlePlayFromList(player.likedTracks, 0, t('library.likedSongs'))"
                    :disabled="player.likedTracks.length === 0"
                    class="px-5 py-2.5 rounded-full bg-[#7C5CFC] hover:bg-[#6D4AFF] text-white text-xs font-semibold flex items-center gap-2 shadow-md shadow-[#7C5CFC]/20 transition-colors disabled:opacity-45 disabled:cursor-not-allowed"
                  >
                    <Play class="w-3.5 h-3.5 fill-current" />
                    <span>{{ t('library.playAll') }}</span>
                  </button>

                  <button
                    type="button"
                    @click="handleShufflePlayList(player.likedTracks, t('library.likedSongs'))"
                    :disabled="player.likedTracks.length === 0"
                    class="px-5 py-2.5 rounded-full bg-white/90 dark:bg-[#1E1A2D]/90 hover:bg-white dark:hover:bg-[#28223B] text-[#1A162B] dark:text-[#F4F2FA] border border-[rgba(120,100,180,0.14)] dark:border-white/10 text-xs font-semibold transition-colors disabled:opacity-45 disabled:cursor-not-allowed"
                  >
                    {{ t('library.shuffleAll') }}
                  </button>
                </div>
              </div>

              <!-- Decorative Stacked Pastel Cards Artwork on the Right -->
              <div class="hidden sm:flex items-center pr-6 select-none pointer-events-none">
                <div
                  class="w-20 h-20 rounded-2xl bg-gradient-to-br from-[#B9F3E4] to-[#C2D9FF] shadow-md -rotate-12 translate-x-4"
                ></div>
                <div
                  class="w-20 h-20 rounded-2xl bg-gradient-to-br from-[#D9C2FF] to-[#B8C0FF] shadow-md rotate-3 z-10"
                ></div>
                <div
                  class="w-20 h-20 rounded-2xl bg-gradient-to-br from-[#FAD0C4] to-[#FDEBC8] shadow-md rotate-12 -translate-x-4 z-20"
                ></div>
              </div>
            </section>

            <!-- Numbered List of Liked Tracks -->
            <section
              class="rounded-3xl bg-white/80 dark:bg-[#1E1A2D]/80 border border-[rgba(120,100,180,0.12)] dark:border-white/[0.07] p-2 divide-y divide-[rgba(120,100,180,0.08)] dark:divide-white/[0.05]"
            >
              <div
                v-if="player.likedTracks.length === 0"
                class="py-12 px-6 text-center space-y-1 text-[#6E6885] dark:text-[#9B94B2]"
              >
                <p class="text-sm font-semibold text-[#1A162B] dark:text-[#F4F2FA]">
                  {{ t('library.likedEmpty') }}
                </p>
                <p class="text-xs">{{ t('library.likedEmptyHint') }}</p>
              </div>
              <TrackCard
                v-for="(track, idx) in player.likedTracks"
                :key="track.video_id + '-liked-' + idx"
                :track="track"
                mode="row"
                :index="idx"
                :show-album="true"
                @play="handlePlayFromList(player.likedTracks, idx, t('library.likedSongs'))"
              />
            </section>
          </template>
        </div>
      </main>

      <!-- Right Slide-over Panel (Up Next / Lyrics / Related) -->
      <QueueDrawer />
    </div>

    <!-- ==================== RESPONSIVE FULLSCREEN MUSIC DETAILS VIEW ==================== -->
    <div
      v-if="player.isFullscreenPlayer"
      class="fixed inset-0 z-50 flex flex-col overflow-y-auto bg-[#F7F6FA] dark:bg-[#12101B] text-[#1A162B] dark:text-[#F4F2FA] transition-colors duration-250"
    >
      <!-- Ambient Pastel Background Glow -->
      <div
        class="pointer-events-none fixed inset-0 bg-[radial-gradient(circle_at_25%_35%,_rgba(217,194,255,0.45),_transparent_55%),radial-gradient(circle_at_75%_65%,_rgba(250,208,196,0.3),_transparent_55%)] dark:bg-[radial-gradient(circle_at_25%_35%,_rgba(139,110,255,0.18),_transparent_55%),radial-gradient(circle_at_75%_65%,_rgba(244,162,184,0.12),_transparent_55%)]"
      ></div>

      <!-- Fullscreen Top Bar -->
      <div
        class="relative z-20 min-h-16 px-4 sm:px-6 lg:px-10 py-3 flex items-center justify-between gap-3 shrink-0"
      >
        <!-- Back / Minimize Button -->
        <button
          type="button"
          @click="player.isFullscreenPlayer = false"
          :title="t('player.exitFullscreen')"
          :aria-label="t('player.exitFullscreen')"
          class="w-9 h-9 rounded-full bg-white/90 dark:bg-[#1E1A2D] border border-[rgba(120,100,180,0.14)] dark:border-white/10 flex items-center justify-center text-[#6E6885] dark:text-[#9B94B2] hover:text-[#1A162B] dark:hover:text-white shadow-sm transition-transform hover:scale-105 shrink-0"
        >
          <ChevronDown class="w-4 h-4" />
        </button>

        <!-- Center Dynamic Playing Source Label -->
        <div class="text-center min-w-0 px-2">
          <p
            class="text-[10px] font-bold uppercase tracking-widest text-[#6E6885] dark:text-[#9B94B2]"
          >
            {{ t('queue.playingFrom') }}
          </p>
          <p class="text-xs sm:text-sm font-bold mt-0.5 truncate max-w-[260px] sm:max-w-md">
            {{ fullscreenSourceLabel }}
          </p>
        </div>

        <!-- Right: Theme Toggle + Sleep Timer Quick Pill + Track Context Menu (...) -->
        <div class="flex items-center gap-2 shrink-0">
          <!-- Sleep Timer Quick Pill -->
          <div class="relative">
            <button
              ref="fullscreenTopSleepRef"
              type="button"
              aria-haspopup="menu"
              :aria-expanded="fullscreenSleepAnchor === 'top'"
              @click="toggleFullscreenSleepMenu('top')"
              :title="
                sleepTimerBadge
                  ? t('player.sleepTimerRemaining', { time: sleepTimerBadge })
                  : t('player.sleepTimer')
              "
              :aria-label="t('player.sleepTimer')"
              :class="[
                'h-9 rounded-full border flex items-center justify-center gap-1.5 shadow-sm transition-all',
                sleepTimerBadge
                  ? 'px-3 bg-[#7C5CFC]/15 border-[#7C5CFC]/35 text-[#7C5CFC] dark:text-[#C4B5FD]'
                  : 'w-9 bg-white/90 dark:bg-[#1E1A2D] border-[rgba(120,100,180,0.14)] dark:border-white/10 text-[#6E6885] dark:text-[#9B94B2] hover:text-[#1A162B] dark:hover:text-white',
              ]"
            >
              <Timer class="w-4 h-4 shrink-0" />
              <span v-if="sleepTimerBadge" class="text-[11px] font-bold tabular-nums">
                {{ sleepTimerBadge }}
              </span>
            </button>

            <SleepTimerPopover
              :open="fullscreenSleepAnchor === 'top'"
              :anchor-el="fullscreenTopSleepRef"
              placement="bottom"
              align="right"
              surface="adaptive"
              @close="fullscreenSleepAnchor = null"
              @select="handleSelectFullscreenSleepTimer"
            />
          </div>

          <button
            type="button"
            @click="player.toggleTheme()"
            :title="player.theme === 'dark' ? t('header.themeLight') : t('header.themeDark')"
            :aria-label="t('header.toggleTheme')"
            class="w-9 h-9 rounded-full bg-white/90 dark:bg-[#1E1A2D] border border-[rgba(120,100,180,0.14)] dark:border-white/10 flex items-center justify-center text-[#6E6885] dark:text-[#9B94B2] hover:text-[#1A162B] dark:hover:text-white shadow-sm"
          >
            <Moon v-if="player.theme === 'light'" class="w-4 h-4" />
            <Sun v-else class="w-4 h-4 text-[#FDEBC8]" />
          </button>

          <button
            type="button"
            @click="handleOpenCurrentTrackMenu($event)"
            :disabled="!currentTrackItem"
            :title="t('menu.moreOptions')"
            :aria-label="t('menu.moreOptions')"
            class="w-9 h-9 rounded-full bg-white/90 dark:bg-[#1E1A2D] border border-[rgba(120,100,180,0.14)] dark:border-white/10 flex items-center justify-center text-[#6E6885] dark:text-[#9B94B2] hover:text-[#1A162B] dark:hover:text-white shadow-sm disabled:opacity-40"
          >
            <MoreHorizontal class="w-4 h-4" />
          </button>
        </div>
      </div>

      <!-- Fullscreen Responsive 2-Column Body -->
      <div
        class="relative z-10 flex-1 w-full max-w-6xl mx-auto px-4 sm:px-6 lg:px-10 py-4 sm:py-6 flex items-center"
      >
        <div
          class="w-full grid grid-cols-1 lg:grid-cols-[minmax(0,1.05fr)_minmax(340px,450px)] xl:grid-cols-[minmax(0,1.15fr)_minmax(380px,490px)] gap-6 lg:gap-10 xl:gap-14 items-center"
        >
          <!-- Left Column: Main Track Details -->
          <div class="flex flex-col items-center justify-center w-full max-w-md mx-auto">
            <div
              @contextmenu.prevent="handleOpenCurrentTrackMenu($event)"
              :class="[
                'w-[min(68vw,270px)] sm:w-[300px] lg:w-[min(34vw,380px)] aspect-square rounded-3xl overflow-hidden shadow-2xl bg-gradient-to-br border border-white/40 dark:border-white/10 flex items-center justify-center',
                getPastelGradient(player.videoId + player.currentTrackTitle),
              ]"
            >
              <img
                v-if="player.currentThumbnailUrl && !player.lowRamNoImages"
                :src="player.currentThumbnailUrl"
                :alt="player.currentTrackTitle"
                loading="lazy"
                decoding="async"
                class="w-full h-full object-cover"
              />
              <Music2 v-else-if="!player.videoId" class="w-16 h-16 text-[#6E6885]/60" />
            </div>

            <!-- Title, Artist & Heart -->
            <div class="w-full flex items-center justify-between mt-6 gap-4">
              <div class="min-w-0 flex-1">
                <h2
                  class="text-xl sm:text-2xl lg:text-3xl font-bold tracking-tight truncate"
                  :title="player.currentTrackTitle"
                >
                  {{ player.currentTrackTitle || t('player.noSongSelected') }}
                </h2>
                <p class="text-xs sm:text-sm text-[#6E6885] dark:text-[#9B94B2] truncate mt-1">
                  {{ player.currentTrackArtist || t('common.unknownArtist')
                  }}{{ player.currentTrackAlbum ? ` • ${player.currentTrackAlbum}` : '' }}
                </p>
              </div>

              <button
                type="button"
                @click="player.toggleLikeTrack()"
                :disabled="!player.videoId"
                :title="
                  player.isTrackLiked(player.videoId)
                    ? t('menu.removeFromLiked')
                    : t('menu.like')
                "
                :aria-label="
                  player.isTrackLiked(player.videoId)
                    ? t('menu.removeFromLiked')
                    : t('menu.like')
                "
                :class="[
                  'w-10 h-10 rounded-full flex items-center justify-center transition-colors shrink-0 disabled:opacity-40',
                  player.isTrackLiked(player.videoId)
                    ? 'text-[#EC4899] bg-[#EC4899]/10'
                    : 'text-[#6E6885] dark:text-[#9B94B2] hover:text-[#EC4899]',
                ]"
              >
                <Heart
                  :class="[
                    'w-5 h-5',
                    player.isTrackLiked(player.videoId) ? 'fill-current' : '',
                  ]"
                />
              </button>
            </div>

            <!-- Full Seek Bar -->
            <div class="w-full mt-4 space-y-1.5">
              <input
                type="range"
                :min="0"
                :max="player.durationSecs || 1"
                step="0.5"
                :value="displayedFullscreenPos"
                :disabled="!player.videoId"
                @pointerdown="handleFullscreenSeekStart"
                @touchstart="handleFullscreenSeekStart"
                @input="handleFullscreenSeekInput"
                @change="handleFullscreenSeekCommit"
                class="w-full h-1.5 bg-[#DFD9F0] dark:bg-[#2B2540] rounded-full appearance-none cursor-pointer accent-[#7C5CFC]"
              />
              <div
                class="flex items-center justify-between text-[11px] text-[#6E6885] dark:text-[#9B94B2] tabular-nums"
              >
                <span>{{ formatTime(displayedFullscreenPos) }}</span>
                <span>{{ formatTime(player.durationSecs) }}</span>
              </div>
            </div>

            <!-- Large Playback Controls -->
            <div class="flex items-center justify-center gap-5 sm:gap-6 mt-3">
              <button
                type="button"
                @click="player.shuffleQueue()"
                :disabled="!player.videoId || player.queue.length < 2"
                :title="t('player.shuffle')"
                :aria-label="t('player.shuffle')"
                class="p-2 text-[#6E6885] dark:text-[#9B94B2] hover:text-[#1A162B] dark:hover:text-white transition-colors disabled:opacity-40"
              >
                <Shuffle class="w-4 h-4" />
              </button>

              <button
                type="button"
                @click="player.prevTrack()"
                :disabled="!player.videoId"
                :title="t('player.previous')"
                :aria-label="t('player.previous')"
                class="p-2 text-[#1A162B] dark:text-[#F4F2FA] hover:scale-110 transition-transform disabled:opacity-40"
              >
                <SkipBack class="w-5 h-5 fill-current" />
              </button>

              <button
                type="button"
                @click="player.togglePlay()"
                :disabled="!player.videoId"
                :title="player.isPlaying ? t('player.pause') : t('player.play')"
                :aria-label="player.isPlaying ? t('player.pause') : t('player.play')"
                class="w-14 h-14 rounded-full bg-[#B8A2FF] hover:bg-[#A68BFF] text-[#1A162B] flex items-center justify-center shadow-lg shadow-[#7C5CFC]/25 hover:scale-105 transition-transform disabled:opacity-40"
              >
                <Loader2 v-if="player.isLoading" class="w-6 h-6 animate-spin" />
                <Pause v-else-if="player.isPlaying" class="w-6 h-6 fill-current" />
                <Play v-else class="w-6 h-6 fill-current ml-0.5" />
              </button>

              <button
                type="button"
                @click="player.nextTrack()"
                :disabled="!player.videoId"
                :title="t('player.next')"
                :aria-label="t('player.next')"
                class="p-2 text-[#1A162B] dark:text-[#F4F2FA] hover:scale-110 transition-transform disabled:opacity-40"
              >
                <SkipForward class="w-5 h-5 fill-current" />
              </button>

              <button
                type="button"
                @click="player.cycleRepeatMode()"
                :title="repeatTooltip"
                :aria-label="repeatTooltip"
                :class="[
                  'p-2 rounded-full transition-colors',
                  player.repeatMode !== 'off'
                    ? 'text-[#7C5CFC] dark:text-[#B497FF] bg-[#7C5CFC]/15'
                    : 'text-[#6E6885] dark:text-[#9B94B2] hover:text-[#1A162B] dark:hover:text-white',
                ]"
              >
                <Repeat1 v-if="player.repeatMode === 'one'" class="w-4 h-4" />
                <Repeat v-else class="w-4 h-4" />
              </button>
            </div>

            <!-- Bottom Utility Row: Lyrics + Radio + Sleep Timer + Mute/Volume -->
            <div class="flex items-center justify-center gap-2.5 mt-5 flex-wrap">
              <button
                type="button"
                @click="player.setRightPanelTab('lyrics')"
                :class="[
                  'px-3.5 py-1.5 rounded-full text-xs font-semibold flex items-center gap-1.5 border transition-colors',
                  player.rightPanelTab === 'lyrics'
                    ? 'bg-[#7C5CFC]/15 border-[#7C5CFC]/35 text-[#7C5CFC] dark:text-[#C4B5FD]'
                    : 'bg-white/80 dark:bg-[#1E1A2D] border-[rgba(120,100,180,0.14)] dark:border-white/10 text-[#6E6885] dark:text-[#9B94B2]',
                ]"
              >
                <MessageSquareQuote class="w-3.5 h-3.5" />
                <span>{{ t('queue.lyrics') }}</span>
              </button>

              <button
                type="button"
                @click="player.toggleAutoplayRadio()"
                :class="[
                  'px-3.5 py-1.5 rounded-full text-xs font-semibold flex items-center gap-1.5 border transition-colors',
                  player.autoplayRadio
                    ? 'bg-[#22C55E]/15 border-[#22C55E]/35 text-[#15803D] dark:text-[#4ADE80]'
                    : 'bg-white/80 dark:bg-[#1E1A2D] border-[rgba(120,100,180,0.14)] dark:border-white/10 text-[#6E6885] dark:text-[#9B94B2]',
                ]"
              >
                <Radio class="w-3.5 h-3.5" />
                <span>{{ player.autoplayRadio ? t('player.radioOn') : t('player.radioOff') }}</span>
              </button>

              <!-- Sleep Timer Utility Button -->
              <div class="relative">
                <button
                  ref="fullscreenBottomSleepRef"
                  type="button"
                  aria-haspopup="menu"
                  :aria-expanded="fullscreenSleepAnchor === 'bottom'"
                  @click="toggleFullscreenSleepMenu('bottom')"
                  :class="[
                    'px-3.5 py-1.5 rounded-full text-xs font-semibold flex items-center gap-1.5 border transition-colors',
                    sleepTimerBadge
                      ? 'bg-[#7C5CFC]/15 border-[#7C5CFC]/35 text-[#7C5CFC] dark:text-[#C4B5FD]'
                      : 'bg-white/80 dark:bg-[#1E1A2D] border-[rgba(120,100,180,0.14)] dark:border-white/10 text-[#6E6885] dark:text-[#9B94B2]',
                  ]"
                >
                  <Timer class="w-3.5 h-3.5" />
                  <span class="tabular-nums">
                    {{ sleepTimerBadge ?? t('player.sleepTimer') }}
                  </span>
                </button>

                <SleepTimerPopover
                  :open="fullscreenSleepAnchor === 'bottom'"
                  :anchor-el="fullscreenBottomSleepRef"
                  placement="top"
                  align="center"
                  surface="adaptive"
                  @close="fullscreenSleepAnchor = null"
                  @select="handleSelectFullscreenSleepTimer"
                />
              </div>

              <!-- Volume Slider with Clickable Mute Button -->
              <div
                class="flex items-center gap-2 px-3 py-1.5 rounded-full bg-white/80 dark:bg-[#1E1A2D] border border-[rgba(120,100,180,0.14)] dark:border-white/10"
              >
                <button
                  type="button"
                  @click="toggleMute"
                  :title="player.volume === 0 ? t('player.unmute') : t('player.mute')"
                  :aria-label="player.volume === 0 ? t('player.unmute') : t('player.mute')"
                  class="text-[#6E6885] dark:text-[#9B94B2] hover:text-[#1A162B] dark:hover:text-white transition-colors"
                >
                  <VolumeX v-if="player.volume === 0" class="w-3.5 h-3.5 text-rose-400" />
                  <Volume2 v-else class="w-3.5 h-3.5" />
                </button>
                <input
                  type="range"
                  min="0"
                  max="1"
                  step="0.01"
                  :value="player.volume"
                  @input="handleFullscreenVolume"
                  :aria-label="t('player.volume')"
                  class="w-20 h-1 bg-[#DFD9F0] dark:bg-[#2B2540] rounded-full appearance-none cursor-pointer accent-[#7C5CFC]"
                />
              </div>
            </div>
          </div>

          <!-- Right Column: Responsive Embedded Up Next | Lyrics | Related Card -->
          <div class="h-[440px] sm:h-[480px] lg:h-[min(70vh,580px)] flex flex-col overflow-hidden">
            <QueueDrawer :embedded="true" />
          </div>
        </div>
      </div>
    </div>

    <!-- Custom YouTube URL / Video ID Modal -->
    <div
      v-if="showCustomStreamModal"
      @click.self="showCustomStreamModal = false"
      class="fixed inset-0 z-[75] bg-black/60 backdrop-blur-sm flex items-center justify-center p-4"
    >
      <div
        role="dialog"
        aria-modal="true"
        class="w-full max-w-md rounded-3xl bg-white dark:bg-[#1E1A2D] border border-[rgba(120,100,180,0.16)] dark:border-white/10 shadow-2xl p-5 sm:p-6 space-y-4"
      >
        <div class="flex items-center justify-between gap-2">
          <h3 class="text-base font-bold">{{ t('library.playUrlTitle') }}</h3>
          <button
            type="button"
            @click="showCustomStreamModal = false"
            :aria-label="t('common.close')"
            class="p-1 rounded-full text-[#6E6885] hover:text-[#1A162B] dark:hover:text-white"
          >
            <X class="w-4 h-4" />
          </button>
        </div>
        <form @submit.prevent="handlePlayCustomYoutube" class="space-y-3">
          <input
            v-model="youtubeInputUrl"
            type="text"
            :placeholder="t('library.playUrlPlaceholder')"
            class="w-full px-4 py-2.5 rounded-2xl text-xs bg-[#F7F6FA] dark:bg-[#161321] border border-[rgba(120,100,180,0.16)] dark:border-white/10 focus:border-[#7C5CFC] focus:outline-none"
          />
          <div class="flex justify-end gap-2">
            <button
              type="button"
              @click="showCustomStreamModal = false"
              class="px-4 py-2 rounded-full text-xs font-semibold text-[#6E6885] hover:text-[#1A162B] dark:hover:text-white"
            >
              {{ t('library.cancel') }}
            </button>
            <button
              type="submit"
              class="px-5 py-2 rounded-full bg-[#7C5CFC] hover:bg-[#6D4AFF] text-white text-xs font-semibold shadow-sm"
            >
              {{ t('library.playUrlSubmit') }}
            </button>
          </div>
        </form>
      </div>
    </div>

    <!-- Google Auth Modal -->
    <AuthModal :open="showAuthModal" @close="showAuthModal = false" />

    <!-- Bottom Floating Dark Pill Player -->
    <PlayerBar :lyrics-open="showLyricsMainView" @open-lyrics-view="handleOpenLyricsView" />

    <!-- Global Overlays -->
    <TrackContextMenu />
    <ToastContainer />
    <PlaylistModal />
  </div>
</template>
