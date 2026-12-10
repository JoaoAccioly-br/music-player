<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'
import {
  BarChart3,
  Clock,
  Disc3,
  Headphones,
  Heart,
  Loader2,
  MoreHorizontal,
  Pause,
  Play,
  RefreshCw,
  Search,
  Trash2,
  Users,
  X,
} from 'lucide-vue-next'
import { formatDurationHuman, useI18n, type TranslationKey } from '../i18n'
import {
  getPastelGradient,
  usePlayerStore,
  type StatsPeriod,
  type TrackItem,
} from '../stores/player'

const player = usePlayerStore()
const { t } = useI18n()

const showClearModal = ref(false)
const isRefreshing = ref(false)
const nowUnixSecs = ref(Math.floor(Date.now() / 1000))
const failedImages = ref<Record<string, boolean>>({})

let refreshSpinTimer: ReturnType<typeof setTimeout> | null = null
let relativeClockTimer: ReturnType<typeof setInterval> | null = null
let isMounted = true

const periodOptions: Array<{ id: StatsPeriod; labelKey: TranslationKey }> = [
  { id: 'today', labelKey: 'stats.periodToday' },
  { id: 'week', labelKey: 'stats.periodWeek' },
  { id: 'month', labelKey: 'stats.periodMonth' },
  { id: 'all', labelKey: 'stats.periodAll' },
]

const stats = computed(() => player.listeningStats)
const hasPlays = computed(() => (stats.value?.total_plays ?? 0) > 0)
const canClearHistory = computed(() => hasPlays.value || player.recentTracks.length > 0)
const topTracks = computed(() => stats.value?.top_tracks ?? [])
const topArtists = computed(() => stats.value?.top_artists ?? [])
const recentItems = computed(() => stats.value?.recent_tracks ?? [])

const maxArtistPlays = computed(() =>
  topArtists.value.reduce((max, item) => Math.max(max, item.play_count), 1)
)

function formatPlays(count: number): string {
  if (count === 1) return t('stats.playSingular')
  return t('stats.playsCount', { n: count })
}

function formatRelativeTime(unixSecs: number): string {
  if (!unixSecs) return ''
  const diff = Math.max(0, nowUnixSecs.value - unixSecs)
  if (diff < 60) return t('stats.justNow')
  const mins = Math.floor(diff / 60)
  if (mins < 60) return t('stats.minutesAgo', { n: mins })
  const hours = Math.floor(mins / 60)
  if (hours < 24) return t('stats.hoursAgo', { n: hours })
  const days = Math.floor(hours / 24)
  return t('stats.daysAgo', { n: days })
}

function getRankBadgeClass(index: number): string {
  if (index === 0) {
    return 'bg-amber-500/15 text-amber-600 dark:bg-amber-400/20 dark:text-amber-300 border border-amber-500/30'
  }
  if (index === 1) {
    return 'bg-[#7C5CFC]/15 text-[#6D4AFF] dark:bg-[#8B6EFF]/20 dark:text-[#C4B5FD] border border-[#7C5CFC]/30'
  }
  if (index === 2) {
    return 'bg-indigo-500/15 text-indigo-600 dark:bg-indigo-400/20 dark:text-indigo-300 border border-indigo-500/30'
  }
  return 'text-[#6E6885] dark:text-[#9B94B2]'
}

function markImageFailed(key: string) {
  failedImages.value = { ...failedImages.value, [key]: true }
}

function showCover(key: string, url: string): boolean {
  return Boolean(url) && !player.lowRamNoImages && !failedImages.value[key]
}

function getArtistInitials(name: string): string {
  const parts = name.trim().split(/\s+/).filter(Boolean)
  if (!parts.length) return '?'
  if (parts.length === 1) return parts[0].slice(0, 2).toUpperCase()
  return (parts[0][0] + parts[1][0]).toUpperCase()
}

function selectPeriod(period: StatsPeriod) {
  nowUnixSecs.value = Math.floor(Date.now() / 1000)
  player.loadListeningStats(period)
}

async function handleRefresh() {
  if (isRefreshing.value) return
  isRefreshing.value = true
  nowUnixSecs.value = Math.floor(Date.now() / 1000)
  try {
    const [ok] = await Promise.all([
      player.loadListeningStats(player.statsPeriod),
      new Promise<void>((resolve) => {
        refreshSpinTimer = setTimeout(() => {
          refreshSpinTimer = null
          resolve()
        }, 380)
      }),
    ])
    if (ok && isMounted) {
      player.showToast(t('toast.statsRefreshed'), 'info')
    }
  } finally {
    isRefreshing.value = false
  }
}

function openClearModal() {
  showClearModal.value = true
}

function closeClearModal() {
  if (player.isClearingStats) return
  showClearModal.value = false
}

async function confirmClearHistory() {
  if (player.isClearingStats) return
  const ok = await player.clearListeningHistory()
  if (ok) {
    showClearModal.value = false
  }
}

function handleKeyDown(event: KeyboardEvent) {
  if (event.key === 'Escape' && showClearModal.value && !player.isClearingStats) {
    event.preventDefault()
    closeClearModal()
  }
}

function handlePlayTopTracks(startIndex = 0) {
  const list: TrackItem[] = topTracks.value.map((entry) => entry.track)
  if (!list.length) return
  player.playTrackList(list, startIndex, t('stats.topTracksSource'))
}

function handleRowContextMenu(event: MouseEvent, track: TrackItem) {
  player.openContextMenu(track, event.clientX, event.clientY)
}

function handleMoreButtonClick(event: MouseEvent, track: TrackItem) {
  const rect = (event.currentTarget as HTMLElement | null)?.getBoundingClientRect()
  const x = rect ? rect.left : event.clientX
  const y = rect ? rect.bottom + 6 : event.clientY
  player.openContextMenu(track, x, y)
}

onMounted(() => {
  isMounted = true
  nowUnixSecs.value = Math.floor(Date.now() / 1000)
  player.loadListeningStats(player.statsPeriod)
  relativeClockTimer = setInterval(() => {
    nowUnixSecs.value = Math.floor(Date.now() / 1000)
  }, 30_000)
  if (typeof window !== 'undefined') {
    window.addEventListener('keydown', handleKeyDown)
  }
})

onUnmounted(() => {
  isMounted = false
  if (refreshSpinTimer) {
    clearTimeout(refreshSpinTimer)
    refreshSpinTimer = null
  }
  if (relativeClockTimer) {
    clearInterval(relativeClockTimer)
    relativeClockTimer = null
  }
  if (typeof window !== 'undefined') {
    window.removeEventListener('keydown', handleKeyDown)
  }
})
</script>

<template>
  <section class="space-y-6 pb-8">
    <!-- Header & Controls -->
    <div class="flex flex-col gap-4 lg:flex-row lg:items-center lg:justify-between">
      <div class="min-w-0 flex-1 space-y-1">
        <div class="flex items-center gap-2.5">
          <div
            class="w-9 h-9 rounded-2xl bg-gradient-to-br from-[#7C5CFC] to-[#F4A2B8] flex items-center justify-center text-white shadow-md shadow-[#7C5CFC]/20 shrink-0"
          >
            <BarChart3 class="w-4 h-4" />
          </div>
          <h1 class="text-xl sm:text-2xl font-bold tracking-tight text-[#1A162B] dark:text-[#F4F2FA]">
            {{ t('stats.title') }}
          </h1>
        </div>
        <p class="text-xs sm:text-sm text-[#6E6885] dark:text-[#9B94B2] max-w-lg">
          {{ t('stats.subtitle') }}
        </p>
      </div>

      <div class="flex flex-wrap sm:flex-nowrap items-center gap-2 shrink-0">
        <!-- Period Switcher Pills -->
        <div
          class="inline-flex items-center h-10 gap-1 p-1 rounded-2xl shrink-0 bg-[#EDE9F5] dark:bg-[#1E1A2D] border border-[rgba(120,100,180,0.12)] dark:border-white/[0.07]"
        >
          <button
            v-for="opt in periodOptions"
            :key="opt.id"
            type="button"
            @click="selectPeriod(opt.id)"
            :class="[
              'h-8 px-2.5 sm:px-3 rounded-xl text-xs font-semibold whitespace-nowrap transition-all',
              player.statsPeriod === opt.id
                ? 'bg-[#7C5CFC] text-white shadow-sm'
                : 'text-[#6E6885] dark:text-[#9B94B2] hover:text-[#1A162B] dark:hover:text-white',
            ]"
          >
            {{ t(opt.labelKey) }}
          </button>
        </div>

        <!-- Refresh Button -->
        <button
          type="button"
          @click="handleRefresh"
          :disabled="isRefreshing || player.isLoadingStats"
          :title="t('stats.refresh')"
          :aria-label="t('stats.refresh')"
          class="inline-flex items-center justify-center w-10 h-10 rounded-2xl shrink-0 bg-white dark:bg-[#1E1A2D] border border-[rgba(120,100,180,0.14)] dark:border-white/10 text-[#6E6885] dark:text-[#9B94B2] hover:text-[#1A162B] dark:hover:text-white hover:bg-[#F7F6FA] dark:hover:bg-white/[0.06] transition-colors disabled:opacity-50"
        >
          <RefreshCw :class="['w-4 h-4', isRefreshing || player.isLoadingStats ? 'animate-spin' : '']" />
        </button>

        <!-- Clear History Button -->
        <button
          v-if="canClearHistory"
          type="button"
          @click="openClearModal"
          :disabled="player.isClearingStats"
          class="inline-flex items-center justify-center gap-1.5 h-10 px-3.5 rounded-2xl text-xs font-semibold whitespace-nowrap shrink-0 border bg-white dark:bg-[#1E1A2D] border-[rgba(120,100,180,0.14)] dark:border-white/10 text-rose-600 dark:text-rose-300 hover:bg-rose-500/10 hover:border-rose-500/30 transition-colors disabled:opacity-50"
        >
          <Trash2 class="w-3.5 h-3.5 shrink-0" />
          <span>{{ t('stats.clearHistory') }}</span>
        </button>
      </div>
    </div>

    <!-- 4 Responsive KPI Cards -->
    <div class="grid grid-cols-2 lg:grid-cols-4 gap-3 sm:gap-4">
      <div
        class="p-4 rounded-2xl bg-white dark:bg-[#1E1A2D] border border-[rgba(120,100,180,0.12)] dark:border-white/[0.07] shadow-sm"
      >
        <div class="flex items-center justify-between text-[#6E6885] dark:text-[#9B94B2] mb-2">
          <span class="text-xs font-medium">{{ t('stats.totalPlays') }}</span>
          <Headphones class="w-4 h-4 text-[#7C5CFC] dark:text-[#B497FF]" />
        </div>
        <p class="text-2xl sm:text-3xl font-bold tabular-nums text-[#1A162B] dark:text-[#F4F2FA]">
          {{ stats?.total_plays ?? 0 }}
        </p>
      </div>

      <div
        class="p-4 rounded-2xl bg-white dark:bg-[#1E1A2D] border border-[rgba(120,100,180,0.12)] dark:border-white/[0.07] shadow-sm"
      >
        <div class="flex items-center justify-between text-[#6E6885] dark:text-[#9B94B2] mb-2">
          <span class="text-xs font-medium">{{ t('stats.listeningTime') }}</span>
          <Clock class="w-4 h-4 text-emerald-500 dark:text-emerald-400" />
        </div>
        <p class="text-2xl sm:text-3xl font-bold tabular-nums text-[#1A162B] dark:text-[#F4F2FA]">
          {{ formatDurationHuman(stats?.total_listened_secs ?? 0) }}
        </p>
      </div>

      <div
        class="p-4 rounded-2xl bg-white dark:bg-[#1E1A2D] border border-[rgba(120,100,180,0.12)] dark:border-white/[0.07] shadow-sm"
      >
        <div class="flex items-center justify-between text-[#6E6885] dark:text-[#9B94B2] mb-2">
          <span class="text-xs font-medium">{{ t('stats.uniqueTracks') }}</span>
          <Disc3 class="w-4 h-4 text-pink-500 dark:text-pink-400" />
        </div>
        <p class="text-2xl sm:text-3xl font-bold tabular-nums text-[#1A162B] dark:text-[#F4F2FA]">
          {{ stats?.unique_tracks ?? 0 }}
        </p>
      </div>

      <div
        class="p-4 rounded-2xl bg-white dark:bg-[#1E1A2D] border border-[rgba(120,100,180,0.12)] dark:border-white/[0.07] shadow-sm"
      >
        <div class="flex items-center justify-between text-[#6E6885] dark:text-[#9B94B2] mb-2">
          <span class="text-xs font-medium">{{ t('stats.uniqueArtists') }}</span>
          <Users class="w-4 h-4 text-amber-500 dark:text-amber-400" />
        </div>
        <p class="text-2xl sm:text-3xl font-bold tabular-nums text-[#1A162B] dark:text-[#F4F2FA]">
          {{ stats?.unique_artists ?? 0 }}
        </p>
      </div>
    </div>

    <!-- Loading State -->
    <div
      v-if="player.isLoadingStats && !stats"
      class="flex flex-col items-center justify-center py-16 text-[#6E6885] dark:text-[#9B94B2] gap-3"
    >
      <Loader2 class="w-6 h-6 animate-spin text-[#7C5CFC]" />
      <p class="text-xs font-medium">{{ t('common.loading') }}</p>
    </div>

    <!-- Empty State -->
    <div
      v-else-if="!hasPlays"
      class="rounded-3xl bg-white dark:bg-[#1E1A2D] border border-[rgba(120,100,180,0.12)] dark:border-white/[0.07] p-8 sm:p-12 text-center flex flex-col items-center gap-4"
    >
      <div
        class="w-16 h-16 rounded-3xl bg-gradient-to-br from-[#7C5CFC]/20 via-[#B497FF]/20 to-[#F4A2B8]/25 flex items-center justify-center text-[#7C5CFC] dark:text-[#B497FF]"
      >
        <Headphones class="w-8 h-8" />
      </div>
      <div class="space-y-1.5 max-w-md">
        <h2 class="text-base sm:text-lg font-bold text-[#1A162B] dark:text-[#F4F2FA]">
          {{ t('stats.emptyTitle') }}
        </h2>
        <p class="text-xs sm:text-sm text-[#6E6885] dark:text-[#9B94B2] leading-relaxed">
          {{ t('stats.emptyDescription') }}
        </p>
      </div>
    </div>

    <!-- Main Stats Content -->
    <template v-else>
      <div class="grid grid-cols-1 xl:grid-cols-[minmax(0,1.4fr)_minmax(280px,1fr)] gap-6">
        <!-- Top Tracks -->
        <div
          class="rounded-3xl bg-white dark:bg-[#1E1A2D] border border-[rgba(120,100,180,0.12)] dark:border-white/[0.07] p-4 sm:p-5 space-y-4"
        >
          <div class="flex items-center justify-between gap-3">
            <h2 class="text-sm sm:text-base font-bold text-[#1A162B] dark:text-[#F4F2FA]">
              {{ t('stats.topTracks') }}
            </h2>
            <button
              v-if="topTracks.length > 0"
              type="button"
              @click="handlePlayTopTracks(0)"
              class="inline-flex items-center gap-1.5 px-3.5 py-1.5 rounded-full bg-[#7C5CFC] hover:bg-[#6D4AFF] text-white text-xs font-semibold shadow-sm shadow-[#7C5CFC]/25 transition-colors"
            >
              <Play class="w-3.5 h-3.5 fill-current" />
              <span>{{ t('stats.playTop') }}</span>
            </button>
          </div>

          <div class="space-y-1">
            <div
              v-for="(item, idx) in topTracks"
              :key="item.track.video_id"
              @click="handlePlayTopTracks(idx)"
              @contextmenu.prevent="handleRowContextMenu($event, item.track)"
              :class="[
                'group flex items-center justify-between gap-3 px-2.5 sm:px-3 py-2 rounded-2xl cursor-pointer transition-all',
                player.videoId === item.track.video_id
                  ? 'bg-[#7C5CFC]/10 dark:bg-[#8B6EFF]/15 border border-[#7C5CFC]/25 dark:border-[#8B6EFF]/30'
                  : 'hover:bg-[#F7F6FA] dark:hover:bg-white/[0.04] border border-transparent',
              ]"
            >
              <div class="flex items-center gap-3 min-w-0 flex-1">
                <!-- Rank Badge -->
                <div
                  :class="[
                    'w-7 h-7 rounded-lg flex items-center justify-center text-[11px] font-bold tabular-nums shrink-0',
                    getRankBadgeClass(idx),
                  ]"
                >
                  <Loader2
                    v-if="player.videoId === item.track.video_id && player.isLoading"
                    class="w-3.5 h-3.5 animate-spin text-[#7C5CFC] dark:text-[#B497FF]"
                  />
                  <Pause
                    v-else-if="player.videoId === item.track.video_id && player.isPlaying"
                    class="w-3.5 h-3.5 fill-current text-[#7C5CFC] dark:text-[#B497FF]"
                  />
                  <span v-else>#{{ idx + 1 }}</span>
                </div>

                <!-- Thumbnail -->
                <div
                  :class="[
                    'w-10 h-10 rounded-xl overflow-hidden shrink-0 bg-gradient-to-br shadow-sm',
                    getPastelGradient(item.track.video_id + item.track.title),
                  ]"
                >
                  <img
                    v-if="showCover(`top-${item.track.video_id}`, item.track.thumbnail_url)"
                    :src="item.track.thumbnail_url"
                    :alt="item.track.title"
                    loading="lazy"
                    decoding="async"
                    @error="markImageFailed(`top-${item.track.video_id}`)"
                    class="w-full h-full object-cover"
                  />
                </div>

                <!-- Title & Artist -->
                <div class="min-w-0 flex-1">
                  <p
                    :class="[
                      'text-xs sm:text-sm font-semibold truncate',
                      player.videoId === item.track.video_id
                        ? 'text-[#7C5CFC] dark:text-[#B497FF]'
                        : 'text-[#1A162B] dark:text-[#F4F2FA]',
                    ]"
                    :title="item.track.title"
                  >
                    {{ item.track.title }}
                  </p>
                  <p class="text-[11px] text-[#6E6885] dark:text-[#9B94B2] truncate">
                    {{ item.track.artist || t('common.unknownArtist') }}
                  </p>
                </div>
              </div>

              <!-- Stats & Actions -->
              <div class="flex items-center gap-2 sm:gap-2.5 shrink-0">
                <span
                  class="px-2 py-0.5 rounded-full text-[11px] font-semibold bg-[#EDE9F5] dark:bg-white/[0.08] text-[#5B3FD9] dark:text-[#C4B5FD] tabular-nums"
                >
                  {{ formatPlays(item.play_count) }}
                </span>

                <span
                  class="hidden sm:inline-block text-[11px] text-[#6E6885] dark:text-[#9B94B2] tabular-nums min-w-[3.75rem] whitespace-nowrap text-right"
                >
                  {{ formatDurationHuman(item.total_listened_secs) }}
                </span>

                <button
                  type="button"
                  @click.stop="player.toggleLikeTrack(item.track)"
                  :title="
                    player.isTrackLiked(item.track.video_id)
                      ? t('menu.removeFromLiked')
                      : t('menu.like')
                  "
                  :class="[
                    'p-1.5 rounded-full transition-colors',
                    player.isTrackLiked(item.track.video_id)
                      ? 'text-[#EC4899] hover:text-[#DB2777]'
                      : 'text-[#9B94B2] opacity-70 sm:opacity-0 sm:group-hover:opacity-100 hover:text-[#EC4899]',
                  ]"
                >
                  <Heart
                    :class="[
                      'w-3.5 h-3.5',
                      player.isTrackLiked(item.track.video_id) ? 'fill-current' : '',
                    ]"
                  />
                </button>

                <button
                  type="button"
                  @click.stop="handleMoreButtonClick($event, item.track)"
                  :title="t('menu.moreOptions')"
                  class="p-1.5 rounded-full text-[#6E6885] dark:text-[#9B94B2] hover:text-[#1A162B] dark:hover:text-white hover:bg-black/5 dark:hover:bg-white/10 transition-colors"
                >
                  <MoreHorizontal class="w-4 h-4" />
                </button>
              </div>
            </div>
          </div>
        </div>

        <!-- Top Artists -->
        <div
          class="rounded-3xl bg-white dark:bg-[#1E1A2D] border border-[rgba(120,100,180,0.12)] dark:border-white/[0.07] p-4 sm:p-5 space-y-4"
        >
          <h2 class="text-sm sm:text-base font-bold text-[#1A162B] dark:text-[#F4F2FA]">
            {{ t('stats.topArtists') }}
          </h2>

          <div class="space-y-2.5">
            <button
              v-for="(artistStat, idx) in topArtists"
              :key="artistStat.artist"
              type="button"
              @click="player.requestArtistSearch(artistStat.artist)"
              :title="t('stats.searchArtistHint', { artist: artistStat.artist })"
              class="group w-full text-left p-2.5 rounded-2xl hover:bg-[#F7F6FA] dark:hover:bg-white/[0.04] transition-all flex items-center gap-3"
            >
              <!-- Rank -->
              <span
                :class="[
                  'w-6 h-6 rounded-lg flex items-center justify-center text-[11px] font-bold tabular-nums shrink-0',
                  getRankBadgeClass(idx),
                ]"
              >
                {{ idx + 1 }}
              </span>

              <!-- Avatar -->
              <div
                :class="[
                  'w-10 h-10 rounded-full overflow-hidden shrink-0 bg-gradient-to-br flex items-center justify-center text-xs font-bold text-[#1A162B] shadow-sm',
                  getPastelGradient(artistStat.artist),
                ]"
              >
                <img
                  v-if="showCover(`artist-${artistStat.artist}`, artistStat.sample_thumbnail_url)"
                  :src="artistStat.sample_thumbnail_url"
                  :alt="artistStat.artist"
                  loading="lazy"
                  decoding="async"
                  @error="markImageFailed(`artist-${artistStat.artist}`)"
                  class="w-full h-full object-cover"
                />
                <span v-else>{{ getArtistInitials(artistStat.artist) }}</span>
              </div>

              <!-- Info + Bar -->
              <div class="min-w-0 flex-1 space-y-1">
                <div class="flex items-center justify-between gap-2">
                  <p
                    class="text-xs sm:text-sm font-semibold truncate text-[#1A162B] dark:text-[#F4F2FA] group-hover:text-[#7C5CFC] dark:group-hover:text-[#B497FF] transition-colors"
                  >
                    {{ artistStat.artist }}
                  </p>
                  <Search
                    class="w-3.5 h-3.5 shrink-0 text-[#9B94B2] opacity-0 group-hover:opacity-100 transition-opacity"
                  />
                </div>

                <div class="flex items-center justify-between text-[11px] text-[#6E6885] dark:text-[#9B94B2] tabular-nums">
                  <span>{{ formatPlays(artistStat.play_count) }}</span>
                  <span>{{ formatDurationHuman(artistStat.total_listened_secs) }}</span>
                </div>

                <div class="h-1.5 w-full rounded-full bg-[#EDE9F5] dark:bg-white/[0.08] overflow-hidden">
                  <div
                    class="h-full rounded-full bg-gradient-to-r from-[#7C5CFC] to-[#F4A2B8] transition-all duration-300"
                    :style="{
                      width: `${Math.max(8, Math.round((artistStat.play_count / maxArtistPlays) * 100))}%`,
                    }"
                  />
                </div>
              </div>
            </button>
          </div>
        </div>
      </div>

      <!-- Recently Played -->
      <div
        v-if="recentItems.length > 0"
        class="rounded-3xl bg-white dark:bg-[#1E1A2D] border border-[rgba(120,100,180,0.12)] dark:border-white/[0.07] p-4 sm:p-5 space-y-4"
      >
        <h2 class="text-sm sm:text-base font-bold text-[#1A162B] dark:text-[#F4F2FA]">
          {{ t('stats.recentlyPlayed') }}
        </h2>

        <div class="grid grid-cols-1 md:grid-cols-2 gap-2">
          <div
            v-for="recent in recentItems"
            :key="`${recent.track.video_id}-${recent.played_at_unix}`"
            @click="player.playTrackWithRadio(recent.track)"
            @contextmenu.prevent="handleRowContextMenu($event, recent.track)"
            :class="[
              'group flex items-center justify-between gap-3 px-3 py-2 rounded-2xl cursor-pointer transition-all',
              player.videoId === recent.track.video_id
                ? 'bg-[#7C5CFC]/10 dark:bg-[#8B6EFF]/15 border border-[#7C5CFC]/25 dark:border-[#8B6EFF]/30'
                : 'hover:bg-[#F7F6FA] dark:hover:bg-white/[0.04] border border-transparent',
            ]"
          >
            <div class="flex items-center gap-3 min-w-0 flex-1">
              <div
                :class="[
                  'w-10 h-10 rounded-xl overflow-hidden shrink-0 bg-gradient-to-br shadow-sm',
                  getPastelGradient(recent.track.video_id + recent.track.title),
                ]"
              >
                <img
                  v-if="showCover(`recent-${recent.track.video_id}`, recent.track.thumbnail_url)"
                  :src="recent.track.thumbnail_url"
                  :alt="recent.track.title"
                  loading="lazy"
                  decoding="async"
                  @error="markImageFailed(`recent-${recent.track.video_id}`)"
                  class="w-full h-full object-cover"
                />
              </div>

              <div class="min-w-0 flex-1">
                <p
                  :class="[
                    'text-xs sm:text-sm font-semibold truncate',
                    player.videoId === recent.track.video_id
                      ? 'text-[#7C5CFC] dark:text-[#B497FF]'
                      : 'text-[#1A162B] dark:text-[#F4F2FA]',
                  ]"
                  :title="recent.track.title"
                >
                  {{ recent.track.title }}
                </p>
                <p class="text-[11px] text-[#6E6885] dark:text-[#9B94B2] truncate">
                  {{ recent.track.artist || t('common.unknownArtist') }}
                </p>
              </div>
            </div>

            <div class="flex items-center gap-2 shrink-0">
              <span class="text-[11px] text-[#6E6885] dark:text-[#9B94B2] tabular-nums">
                {{ formatRelativeTime(recent.played_at_unix) }}
              </span>

              <button
                type="button"
                @click.stop="handleMoreButtonClick($event, recent.track)"
                :title="t('menu.moreOptions')"
                class="p-1.5 rounded-full text-[#6E6885] dark:text-[#9B94B2] hover:text-[#1A162B] dark:hover:text-white hover:bg-black/5 dark:hover:bg-white/10 transition-colors"
              >
                <MoreHorizontal class="w-4 h-4" />
              </button>
            </div>
          </div>
        </div>
      </div>
    </template>

    <!-- Clear History Confirmation Modal -->
    <Teleport to="body">
      <Transition name="modal-fade">
        <div
          v-if="showClearModal"
          @click.self="closeClearModal"
          class="fixed inset-0 z-[75] bg-black/60 backdrop-blur-sm flex items-center justify-center p-4"
        >
          <div
            role="dialog"
            aria-modal="true"
            aria-labelledby="clear-stats-modal-title"
            class="w-full max-w-md rounded-3xl bg-white dark:bg-[#1E1A2D] border border-[rgba(120,100,180,0.16)] dark:border-white/10 shadow-2xl p-6 space-y-5 text-[#1A162B] dark:text-[#F4F2FA]"
          >
            <div class="flex items-start justify-between gap-3">
              <div class="flex items-center gap-3 min-w-0">
                <div
                  class="w-10 h-10 rounded-2xl bg-rose-500/15 dark:bg-rose-500/20 text-rose-600 dark:text-rose-400 flex items-center justify-center shrink-0"
                >
                  <Trash2 class="w-5 h-5" />
                </div>
                <h3 id="clear-stats-modal-title" class="text-base font-bold leading-snug">
                  {{ t('stats.clearModalTitle') }}
                </h3>
              </div>

              <button
                type="button"
                @click="closeClearModal"
                :disabled="player.isClearingStats"
                :aria-label="t('common.close')"
                class="p-1.5 rounded-full text-[#6E6885] dark:text-[#9B94B2] hover:text-[#1A162B] dark:hover:text-white hover:bg-black/5 dark:hover:bg-white/10 transition-colors disabled:opacity-50 shrink-0"
              >
                <X class="w-4 h-4" />
              </button>
            </div>

            <p class="text-xs sm:text-sm text-[#6E6885] dark:text-[#9B94B2] leading-relaxed">
              {{ t('stats.clearModalDescription') }}
            </p>

            <div class="flex items-center justify-end gap-2.5 pt-1">
              <button
                type="button"
                @click="closeClearModal"
                :disabled="player.isClearingStats"
                class="px-4 py-2 rounded-full bg-[#EDE9F5] dark:bg-[#252038] hover:bg-[#E2DCF2] dark:hover:bg-[#2F2946] text-xs font-semibold text-[#1A162B] dark:text-[#F4F2FA] transition-colors disabled:opacity-50"
              >
                {{ t('stats.cancelClear') }}
              </button>
              <button
                type="button"
                @click="confirmClearHistory"
                :disabled="player.isClearingStats"
                class="inline-flex items-center gap-1.5 px-5 py-2 rounded-full bg-rose-500 hover:bg-rose-600 text-white text-xs font-semibold shadow-md shadow-rose-500/25 transition-colors disabled:opacity-60 disabled:cursor-not-allowed"
              >
                <Loader2 v-if="player.isClearingStats" class="w-3.5 h-3.5 animate-spin" />
                <Trash2 v-else class="w-3.5 h-3.5" />
                <span>{{ player.isClearingStats ? t('stats.clearing') : t('stats.clearHistory') }}</span>
              </button>
            </div>
          </div>
        </div>
      </Transition>
    </Teleport>
  </section>
</template>

<style scoped>
.modal-fade-enter-active,
.modal-fade-leave-active {
  transition: opacity 0.18s ease;
}

.modal-fade-enter-from,
.modal-fade-leave-to {
  opacity: 0;
}
</style>
