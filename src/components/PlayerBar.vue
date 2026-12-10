<script setup lang="ts">
import { computed, onUnmounted, ref, watch } from 'vue'
import {
  AlertCircle,
  ChevronUp,
  Heart,
  ListMusic,
  Loader2,
  MessageSquareQuote,
  MoreHorizontal,
  Music2,
  Pause,
  Play,
  Radio,
  Repeat,
  Repeat1,
  Shuffle,
  SkipBack,
  SkipForward,
  Timer,
  Volume2,
  VolumeX,
  X,
} from 'lucide-vue-next'
import { useI18n } from '../i18n'
import { formatTime, getPastelGradient, usePlayerStore, type TrackItem } from '../stores/player'
import SleepTimerPopover from './SleepTimerPopover.vue'

const props = defineProps<{
  lyricsOpen?: boolean
}>()

const emit = defineEmits<{
  (e: 'open-lyrics-view'): void
}>()

const player = usePlayerStore()
const { t } = useI18n()

const previousVolume = ref(0.8)
const isSeeking = ref(false)
const seekPreviewSecs = ref(0)
const sleepMenuOpen = ref(false)
const sleepTriggerRef = ref<HTMLElement | null>(null)

const hasTrack = computed(() => Boolean(player.videoId && player.videoId.trim()))

const currentTrackItem = computed<TrackItem | null>(() => {
  if (!hasTrack.value) return null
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

const currentGradient = computed(() =>
  getPastelGradient((player.videoId || 'idle') + (player.currentTrackTitle || ''))
)

const isCurrentLiked = computed(() => (hasTrack.value ? player.isTrackLiked(player.videoId) : false))

const displayedPositionSecs = computed(() =>
  isSeeking.value ? seekPreviewSecs.value : player.positionSecs
)

const progressPercent = computed(() => {
  if (!hasTrack.value) return 0
  const dur = player.durationSecs || 1
  return Math.min(100, Math.max(0, (displayedPositionSecs.value / dur) * 100))
})

const repeatLabel = computed(() => {
  if (player.repeatMode === 'one') return t('player.repeatOne')
  if (player.repeatMode === 'all') return t('player.repeatAll')
  return t('player.repeatOff')
})

const sleepTimerBadge = computed(() => {
  if (player.sleepTimerRemainingSecs === null) return null
  return formatTime(player.sleepTimerRemainingSecs)
})

let volumeDebounceTimer: ReturnType<typeof setTimeout> | null = null
function handleVolumeInput(event: Event) {
  const target = event.target as HTMLInputElement
  const val = parseFloat(target.value)
  player.volume = val
  if (volumeDebounceTimer) clearTimeout(volumeDebounceTimer)
  volumeDebounceTimer = setTimeout(() => {
    volumeDebounceTimer = null
    player.setVolume(val)
  }, 40)
}

watch(
  () => player.isFullscreenPlayer,
  (isFullscreen) => {
    if (isFullscreen) {
      sleepMenuOpen.value = false
    }
  }
)

onUnmounted(() => {
  if (volumeDebounceTimer) {
    clearTimeout(volumeDebounceTimer)
    volumeDebounceTimer = null
  }
})

function handleSeekStart() {
  if (!hasTrack.value) return
  isSeeking.value = true
  seekPreviewSecs.value = player.positionSecs
}

function handleSeekInput(event: Event) {
  if (!hasTrack.value) return
  const target = event.target as HTMLInputElement
  isSeeking.value = true
  seekPreviewSecs.value = parseFloat(target.value)
}

function handleSeekCommit(event: Event) {
  if (!hasTrack.value) return
  const target = event.target as HTMLInputElement
  const val = parseFloat(target.value)
  isSeeking.value = false
  player.seekTo(val)
}

function toggleMute() {
  if (player.volume > 0) {
    previousVolume.value = player.volume
    player.setVolume(0)
  } else {
    player.setVolume(previousVolume.value || 0.8)
  }
}

function handleOpenCurrentTrackMenu(event: MouseEvent) {
  if (!currentTrackItem.value) return
  player.openContextMenu(currentTrackItem.value, event.clientX, event.clientY)
}

function handleOpenFullscreen() {
  if (!hasTrack.value) return
  player.toggleFullscreenPlayer()
}

function handleSelectSleepTimer(minutes: number | null) {
  sleepMenuOpen.value = false
  player.setSleepTimer(minutes)
}
</script>

<template>
  <!-- Discreet Error Toast visible in both normal and fullscreen modes -->
  <div
    v-if="player.errorMessage"
    class="fixed bottom-24 left-1/2 -translate-x-1/2 w-[calc(100%-1.5rem)] sm:w-[calc(100%-3rem)] max-w-xl z-50 pointer-events-auto flex items-center justify-between gap-3 px-4 py-2.5 rounded-2xl bg-rose-950/95 border border-rose-500/40 text-rose-100 text-xs shadow-xl backdrop-blur-md"
  >
    <div class="flex items-center gap-2 min-w-0">
      <AlertCircle class="w-4 h-4 text-rose-400 shrink-0" />
      <span class="break-words">{{ player.errorMessage }}</span>
    </div>
    <button
      type="button"
      @click="player.dismissError()"
      :aria-label="t('common.dismiss')"
      class="p-1 rounded-full hover:bg-white/10 text-rose-200 transition-colors shrink-0"
    >
      <X class="w-3.5 h-3.5" />
    </button>
  </div>

  <div
    v-if="!player.isFullscreenPlayer"
    class="fixed bottom-3.5 left-1/2 -translate-x-1/2 w-[calc(100%-1.25rem)] sm:w-[calc(100%-2.5rem)] max-w-4xl z-30 pointer-events-none flex flex-col items-center gap-2"
  >
    <!-- Floating Dark Pill Player -->
    <footer
      class="pointer-events-auto relative w-full rounded-[28px] bg-[#231E36]/95 dark:bg-[#1D182E]/95 backdrop-blur-xl border border-white/10 shadow-[0_14px_40px_rgba(18,16,27,0.45)] px-3.5 sm:px-5 pt-2.5 pb-3 text-white"
    >
      <div class="flex items-center justify-between gap-2 sm:gap-3">
        <!-- Left: Cover + Track Info + Time + Quick Menu -->
        <div
          @click="handleOpenFullscreen"
          @contextmenu.prevent="handleOpenCurrentTrackMenu($event)"
          :class="[
            'flex items-center gap-2.5 sm:gap-3 flex-1 min-w-0 group',
            hasTrack ? 'cursor-pointer' : 'cursor-default',
          ]"
          :title="hasTrack ? t('player.fullscreen') : t('player.noSongSelected')"
        >
          <div
            :class="[
              'w-10 h-10 sm:w-11 sm:h-11 rounded-2xl bg-gradient-to-br flex items-center justify-center shrink-0 shadow-md overflow-hidden relative transition-transform',
              hasTrack
                ? `${currentGradient} group-hover:scale-105`
                : 'from-[#352E52] to-[#26203C] border border-white/10',
            ]"
          >
            <img
              v-if="hasTrack && player.currentThumbnailUrl && !player.lowRamNoImages"
              :src="player.currentThumbnailUrl"
              :alt="player.currentTrackTitle"
              loading="lazy"
              decoding="async"
              class="w-full h-full object-cover"
            />
            <Music2 v-else-if="!hasTrack" class="w-4 h-4 text-[#A89FC4]/70" />

            <div
              v-if="hasTrack && player.isLoading"
              class="absolute inset-0 bg-black/55 flex items-center justify-center"
            >
              <Loader2 class="w-4 h-4 text-white animate-spin" />
            </div>
          </div>

          <div class="min-w-0 flex-1">
            <template v-if="hasTrack">
              <p
                class="text-xs sm:text-sm font-bold text-white truncate group-hover:text-[#D9C2FF] transition-colors"
                :title="player.currentTrackTitle"
              >
                {{ player.currentTrackTitle }}
              </p>
              <p class="text-[11px] text-[#A89FC4] truncate tabular-nums">
                {{ player.currentTrackArtist || t('common.unknownArtist') }} •
                {{ formatTime(displayedPositionSecs) }} / {{ formatTime(player.durationSecs) }}
              </p>
            </template>
            <template v-else>
              <p class="text-xs sm:text-sm font-semibold text-white/80 truncate">
                {{ t('player.noSongSelected') }}
              </p>
              <p class="text-[11px] text-[#A89FC4]/80 truncate">
                {{ t('player.chooseSongPrompt') }}
              </p>
            </template>
          </div>

          <button
            v-if="hasTrack"
            type="button"
            @click.stop="handleOpenCurrentTrackMenu($event)"
            :title="t('menu.moreOptions')"
            :aria-label="t('menu.moreOptions')"
            class="hidden sm:flex p-1.5 rounded-full text-[#A89FC4] hover:text-white hover:bg-white/10 transition-colors shrink-0"
          >
            <MoreHorizontal class="w-3.5 h-3.5" />
          </button>
        </div>

        <!-- Center: Playback Controls -->
        <div class="flex items-center justify-center gap-1.5 sm:gap-2.5 md:gap-3 shrink-0">
          <!-- Shuffle -->
          <button
            type="button"
            @click="player.shuffleQueue()"
            :disabled="!hasTrack || player.queue.length < 2"
            :title="t('player.shuffle')"
            :aria-label="t('player.shuffle')"
            class="p-1.5 text-[#A89FC4] hover:text-white transition-colors rounded-full hover:bg-white/10 disabled:opacity-35 disabled:cursor-not-allowed"
          >
            <Shuffle class="w-3.5 h-3.5" />
          </button>

          <!-- Prev -->
          <button
            type="button"
            @click="player.prevTrack()"
            :disabled="!hasTrack"
            :title="t('player.previous')"
            :aria-label="t('player.previous')"
            class="p-1.5 text-[#E2DCF5] hover:text-white transition-colors rounded-full hover:bg-white/10 disabled:opacity-35 disabled:cursor-not-allowed"
          >
            <SkipBack class="w-4 h-4 fill-current" />
          </button>

          <!-- Play / Pause Circular Lavender Highlight -->
          <button
            type="button"
            @click="player.togglePlay()"
            :disabled="!hasTrack"
            :title="player.isPlaying ? t('player.pause') : t('player.play')"
            :aria-label="player.isPlaying ? t('player.pause') : t('player.play')"
            class="w-9 h-9 sm:w-10 sm:h-10 rounded-full bg-[#B8A2FF] hover:bg-[#CBB9FF] active:scale-95 text-[#1A162B] flex items-center justify-center transition-all shadow-md hover:scale-105 disabled:opacity-40 disabled:hover:scale-100 disabled:cursor-not-allowed"
          >
            <Loader2 v-if="hasTrack && player.isLoading" class="w-4 h-4 animate-spin text-[#1A162B]" />
            <Pause v-else-if="hasTrack && player.isPlaying" class="w-4 h-4 fill-current" />
            <Play v-else class="w-4 h-4 fill-current ml-0.5" />
          </button>

          <!-- Next -->
          <button
            type="button"
            @click="player.nextTrack()"
            :disabled="!hasTrack"
            :title="t('player.next')"
            :aria-label="t('player.next')"
            class="p-1.5 text-[#E2DCF5] hover:text-white transition-colors rounded-full hover:bg-white/10 disabled:opacity-35 disabled:cursor-not-allowed"
          >
            <SkipForward class="w-4 h-4 fill-current" />
          </button>

          <!-- Repeat -->
          <button
            type="button"
            @click="player.cycleRepeatMode()"
            :title="repeatLabel"
            :aria-label="repeatLabel"
            :class="[
              'p-1.5 transition-colors rounded-full',
              player.repeatMode !== 'off'
                ? 'text-[#C4B5FD] bg-[#8B6EFF]/25'
                : 'text-[#A89FC4] hover:text-white hover:bg-white/10',
            ]"
          >
            <Repeat1 v-if="player.repeatMode === 'one'" class="w-3.5 h-3.5" />
            <Repeat v-else class="w-3.5 h-3.5" />
          </button>
        </div>

        <!-- Right: Like, Lyrics, Sleep Timer, Radio, Queue, Volume & Expand -->
        <div class="flex items-center justify-end gap-1 sm:gap-1.5 flex-1 min-w-0">
          <!-- Heart (Like) -->
          <button
            type="button"
            @click="player.toggleLikeTrack()"
            :disabled="!hasTrack"
            :title="isCurrentLiked ? t('menu.removeFromLiked') : t('menu.like')"
            :aria-label="isCurrentLiked ? t('menu.removeFromLiked') : t('menu.like')"
            :class="[
              'p-1.5 rounded-full transition-colors disabled:opacity-35 disabled:cursor-not-allowed',
              isCurrentLiked
                ? 'text-[#F472B6] hover:text-[#EC4899]'
                : 'text-[#A89FC4] hover:text-white hover:bg-white/10',
            ]"
          >
            <Heart :class="['w-3.5 h-3.5', isCurrentLiked ? 'fill-current' : '']" />
          </button>

          <!-- Lyrics Button -->
          <button
            type="button"
            @click="emit('open-lyrics-view')"
            :disabled="!hasTrack"
            :title="t('queue.lyrics')"
            :aria-label="t('queue.lyrics')"
            :class="[
              'p-1.5 rounded-full transition-colors disabled:opacity-35 disabled:cursor-not-allowed',
              props.lyricsOpen || (player.rightPanelOpen && player.rightPanelTab === 'lyrics')
                ? 'bg-[#8B6EFF]/30 text-[#DDD6FE]'
                : 'text-[#A89FC4] hover:text-white hover:bg-white/10',
            ]"
          >
            <MessageSquareQuote class="w-3.5 h-3.5" />
          </button>

          <!-- Sleep Timer Popover Trigger -->
          <div class="relative shrink-0">
            <button
              ref="sleepTriggerRef"
              type="button"
              aria-haspopup="menu"
              :aria-expanded="sleepMenuOpen"
              @click="sleepMenuOpen = !sleepMenuOpen"
              :title="
                sleepTimerBadge
                  ? t('player.sleepTimerRemaining', { time: sleepTimerBadge })
                  : t('player.sleepTimer')
              "
              :aria-label="t('player.sleepTimer')"
              :class="[
                'h-7 rounded-full flex items-center justify-center gap-1 transition-all border',
                sleepTimerBadge
                  ? 'px-2 bg-[#8B6EFF]/25 border-[#8B6EFF]/45 text-[#DDD6FE]'
                  : 'w-7 bg-transparent border-transparent text-[#A89FC4] hover:text-white hover:bg-white/10',
              ]"
            >
              <Timer class="w-3.5 h-3.5 shrink-0" />
              <span v-if="sleepTimerBadge" class="text-[10px] font-bold tabular-nums">
                {{ sleepTimerBadge }}
              </span>
            </button>

            <SleepTimerPopover
              :open="sleepMenuOpen"
              :anchor-el="sleepTriggerRef"
              placement="top"
              align="right"
              surface="dark"
              @close="sleepMenuOpen = false"
              @select="handleSelectSleepTimer"
            />
          </div>

          <!-- Autoplay Radio Badge -->
          <button
            type="button"
            @click="player.toggleAutoplayRadio()"
            :title="player.autoplayRadio ? t('player.radioOn') : t('player.radioOff')"
            :aria-label="player.autoplayRadio ? t('player.radioOn') : t('player.radioOff')"
            :class="[
              'w-7 h-7 rounded-full flex items-center justify-center border transition-all shrink-0',
              player.autoplayRadio
                ? 'bg-[#22C55E]/20 border-[#22C55E]/40 text-[#4ADE80]'
                : 'bg-white/5 border-white/10 text-[#A89FC4] hover:text-white',
            ]"
          >
            <Radio class="w-3.5 h-3.5" />
          </button>

          <!-- Queue Drawer Toggle -->
          <button
            type="button"
            @click="player.openRightPanel('queue')"
            :title="t('queue.upNext')"
            :aria-label="t('queue.upNext')"
            :class="[
              'p-1.5 rounded-full transition-colors shrink-0',
              player.rightPanelOpen && player.rightPanelTab === 'queue'
                ? 'bg-[#8B6EFF]/30 text-[#DDD6FE]'
                : 'text-[#A89FC4] hover:text-white hover:bg-white/10',
            ]"
          >
            <ListMusic class="w-3.5 h-3.5" />
          </button>

          <!-- Mute + Compact Volume Slider -->
          <div class="hidden md:flex items-center gap-1.5 ml-0.5 shrink-0">
            <button
              type="button"
              @click="toggleMute"
              class="p-1 text-[#A89FC4] hover:text-white transition-colors"
              :title="player.volume === 0 ? t('player.unmute') : t('player.mute')"
              :aria-label="player.volume === 0 ? t('player.unmute') : t('player.mute')"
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
              @input="handleVolumeInput"
              :aria-label="t('player.volume')"
              class="hidden lg:block w-14 xl:w-16 h-1 bg-white/20 rounded-full appearance-none cursor-pointer accent-[#B8A2FF]"
            />
          </div>

          <!-- Fullscreen Expand Button -->
          <button
            type="button"
            @click="handleOpenFullscreen"
            :disabled="!hasTrack"
            :title="t('player.fullscreen')"
            :aria-label="t('player.fullscreen')"
            class="p-1.5 rounded-full text-[#A89FC4] hover:text-white hover:bg-white/10 transition-colors shrink-0 disabled:opacity-35 disabled:cursor-not-allowed"
          >
            <ChevronUp class="w-4 h-4" />
          </button>
        </div>
      </div>

      <!-- Integrated Bottom Progress Bar inside the Pill -->
      <div class="mt-2 relative w-full h-1 rounded-full bg-white/15 overflow-hidden flex items-center">
        <div
          class="w-full h-full bg-gradient-to-r from-[#8B6EFF] to-[#D9C2FF] rounded-full origin-left transition-transform duration-150 will-change-transform"
          :style="{ transform: `scaleX(${progressPercent / 100})` }"
        ></div>
        <input
          type="range"
          :min="0"
          :max="player.durationSecs || 1"
          step="0.5"
          :value="displayedPositionSecs"
          :disabled="!hasTrack"
          @pointerdown="handleSeekStart"
          @touchstart="handleSeekStart"
          @input="handleSeekInput"
          @change="handleSeekCommit"
          :aria-label="t('queue.nowPlaying')"
          class="absolute inset-0 w-full h-full opacity-0 cursor-pointer disabled:cursor-default"
        />
      </div>
    </footer>
  </div>
</template>
