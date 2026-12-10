<script setup lang="ts">
import { computed, nextTick, watch } from 'vue'
import {
  ChevronDown,
  ChevronUp,
  ListMusic,
  Loader2,
  Maximize2,
  MoreHorizontal,
  Plus,
  Radio,
  RefreshCw,
  Repeat,
  Repeat1,
  Shuffle,
  Trash2,
  X,
} from 'lucide-vue-next'
import { useI18n, type TranslationKey } from '../i18n'
import {
  computeActiveLyricIndex,
  formatTime,
  getLyricLineSeekSecs,
  getPastelGradient,
  usePlayerStore,
  type RightPanelTab,
  type TrackItem,
} from '../stores/player'

const props = withDefaults(
  defineProps<{
    embedded?: boolean
  }>(),
  {
    embedded: false,
  }
)

const player = usePlayerStore()
const { t } = useI18n()

const tabs: Array<{ id: RightPanelTab; labelKey: TranslationKey }> = [
  { id: 'queue', labelKey: 'queue.upNext' },
  { id: 'lyrics', labelKey: 'queue.lyrics' },
  { id: 'related', labelKey: 'queue.related' },
]

const repeatTooltip = computed(() => {
  if (player.repeatMode === 'one') return t('player.repeatOne')
  if (player.repeatMode === 'all') return t('player.repeatAll')
  return t('player.repeatOff')
})

const isLyricsVisible = computed(
  () =>
    player.rightPanelTab === 'lyrics' &&
    (props.embedded || (player.rightPanelOpen && !player.isFullscreenPlayer))
)

const activeLyricIndex = computed(() => {
  if (!isLyricsVisible.value) return -1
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
  if (idx < 0 || !isLyricsVisible.value) return
  await nextTick()
  lyricLineEls.get(idx)?.scrollIntoView({ behavior: 'smooth', block: 'center' })
}

watch(activeLyricIndex, (idx) => {
  scrollActiveLyricIntoView(idx)
})

watch(isLyricsVisible, (visible) => {
  if (visible && activeLyricIndex.value >= 0) {
    scrollActiveLyricIntoView(activeLyricIndex.value)
  }
})

function seekToLyricLine(lineIdx: number) {
  const timed = player.lyrics?.timedLines ?? []
  if (!timed.length) return
  const targetSec = getLyricLineSeekSecs(player.lyrics, lineIdx, player.durationSecs)
  player.seekTo(targetSec)
}

function handleOpenMenu(event: MouseEvent, track: TrackItem) {
  player.openContextMenu(track, event.clientX, event.clientY)
}
</script>

<template>
  <aside
    v-if="embedded || player.rightPanelOpen"
    :class="[
      'flex flex-col overflow-hidden transition-colors duration-200',
      embedded
        ? 'w-full h-full rounded-3xl bg-white/90 dark:bg-[#1E1A2D]/95 border border-[rgba(120,100,180,0.14)] dark:border-white/[0.08] shadow-xl'
        : 'w-80 sm:w-96 shrink-0 h-full border-l border-[rgba(120,100,180,0.12)] dark:border-white/[0.07] bg-[#FAF9FC]/95 dark:bg-[#161321]/95 backdrop-blur-xl z-20',
    ]"
  >
    <!-- Top 3-Tab Pill Switcher: Up Next | Lyrics | Related -->
    <div class="p-4 pb-2 flex items-center justify-between gap-2 shrink-0">
      <div
        class="flex-1 grid grid-cols-3 p-1 rounded-full bg-[#EDE9F5] dark:bg-[#12101B] border border-[rgba(120,100,180,0.1)] dark:border-white/[0.06]"
      >
        <button
          v-for="tab in tabs"
          :key="tab.id"
          type="button"
          @click="player.setRightPanelTab(tab.id)"
          :class="[
            'py-1.5 px-2 rounded-full text-xs font-semibold transition-all text-center truncate',
            player.rightPanelTab === tab.id
              ? 'bg-white dark:bg-[#2B2540] text-[#1A162B] dark:text-[#F4F2FA] shadow-sm'
              : 'text-[#6E6885] dark:text-[#9B94B2] hover:text-[#1A162B] dark:hover:text-white',
          ]"
        >
          {{ t(tab.labelKey) }}
        </button>
      </div>

      <button
        v-if="!embedded"
        type="button"
        @click="player.rightPanelOpen = false"
        :title="t('common.close')"
        :aria-label="t('common.close')"
        class="w-7 h-7 rounded-full flex items-center justify-center text-[#6E6885] dark:text-[#9B94B2] hover:text-[#1A162B] dark:hover:text-white hover:bg-black/5 dark:hover:bg-white/10 transition-colors shrink-0"
      >
        <X class="w-4 h-4" />
      </button>
    </div>

    <!-- ==================== TAB 1: UP NEXT (QUEUE) ==================== -->
    <template v-if="player.rightPanelTab === 'queue'">
      <!-- Queue Subheader -->
      <div class="px-4 py-2 flex items-center justify-between gap-2 text-xs shrink-0">
        <span class="text-[#6E6885] dark:text-[#9B94B2] font-medium truncate">
          {{ t('queue.trackCount', { n: player.queue.length }) }} •
          <button
            type="button"
            @click="player.toggleAutoplayRadio()"
            :class="[
              'hover:underline font-medium',
              player.autoplayRadio
                ? 'text-[#16A34A] dark:text-[#4ADE80]'
                : 'text-[#6E6885] dark:text-[#9B94B2]',
            ]"
          >
            {{ player.autoplayRadio ? t('player.radioOn') : t('player.radioOff') }}
          </button>
        </span>

        <div class="flex items-center gap-1 shrink-0">
          <button
            type="button"
            @click="player.shuffleQueue()"
            :disabled="player.queue.length < 2"
            :title="t('player.shuffle')"
            :aria-label="t('player.shuffle')"
            class="p-1.5 rounded-lg bg-[#EDE9F5]/80 dark:bg-[#252038] text-[#6E6885] dark:text-[#9B94B2] hover:text-[#1A162B] dark:hover:text-white transition-colors disabled:opacity-40 disabled:cursor-not-allowed"
          >
            <Shuffle class="w-3.5 h-3.5" />
          </button>

          <button
            type="button"
            @click="player.cycleRepeatMode()"
            :title="repeatTooltip"
            :aria-label="repeatTooltip"
            :class="[
              'p-1.5 rounded-lg transition-colors',
              player.repeatMode !== 'off'
                ? 'bg-[#7C5CFC]/20 text-[#7C5CFC] dark:text-[#B497FF]'
                : 'bg-[#EDE9F5]/80 dark:bg-[#252038] text-[#6E6885] dark:text-[#9B94B2] hover:text-[#1A162B] dark:hover:text-white',
            ]"
          >
            <Repeat1 v-if="player.repeatMode === 'one'" class="w-3.5 h-3.5" />
            <Repeat v-else class="w-3.5 h-3.5" />
          </button>

          <button
            v-if="player.queue.length > 1"
            type="button"
            @click="player.clearQueue()"
            :title="t('queue.clear')"
            :aria-label="t('queue.clear')"
            class="p-1.5 rounded-lg bg-[#EDE9F5]/80 dark:bg-[#252038] text-[#6E6885] dark:text-[#9B94B2] hover:text-rose-500 transition-colors"
          >
            <Trash2 class="w-3.5 h-3.5" />
          </button>
        </div>
      </div>

      <!-- Empty Queue State -->
      <div
        v-if="player.queue.length === 0"
        class="flex-1 flex flex-col items-center justify-center text-center px-6 py-10 gap-2.5 text-[#6E6885] dark:text-[#9B94B2]"
      >
        <div
          class="w-12 h-12 rounded-2xl bg-[#EDE9F5] dark:bg-[#252038] flex items-center justify-center text-[#7C5CFC] dark:text-[#B497FF]"
        >
          <ListMusic class="w-6 h-6" />
        </div>
        <p class="text-xs font-semibold text-[#1A162B] dark:text-[#F4F2FA]">
          {{ t('queue.empty') }}
        </p>
        <p class="text-[11px] leading-relaxed max-w-[240px]">
          {{ t('queue.emptyHint') }}
        </p>
      </div>

      <!-- Queue Tracks List -->
      <div v-else class="flex-1 overflow-y-auto px-3 py-1 space-y-1">
        <div
          v-for="(item, idx) in player.queue"
          :key="item.video_id + '-' + idx"
          @click="player.playQueueIndex(idx)"
          @contextmenu.prevent="handleOpenMenu($event, item)"
          :class="[
            'group flex items-center justify-between gap-2 p-2 rounded-2xl cursor-pointer transition-all',
            idx === player.queueIndex
              ? 'bg-[#EBE4FF] dark:bg-[#2B224B] border border-[#7C5CFC]/25 dark:border-[#8B6EFF]/35 shadow-sm'
              : 'hover:bg-white/70 dark:hover:bg-[#1E1A2D]/70 border border-transparent',
          ]"
        >
          <div class="flex items-center gap-2.5 min-w-0 flex-1">
            <!-- Pastel Cover / Thumbnail -->
            <div
              :class="[
                'w-9 h-9 rounded-xl overflow-hidden shrink-0 flex items-center justify-center bg-gradient-to-br shadow-sm',
                getPastelGradient(item.video_id + item.title),
              ]"
            >
              <img
                v-if="item.thumbnail_url && !player.lowRamNoImages"
                :src="item.thumbnail_url"
                :alt="item.title"
                loading="lazy"
                decoding="async"
                class="w-full h-full object-cover"
              />
            </div>

            <div class="min-w-0 flex-1">
              <p
                :class="[
                  'text-xs font-semibold truncate',
                  idx === player.queueIndex
                    ? 'text-[#6D4AFF] dark:text-[#C4B5FD]'
                    : 'text-[#1A162B] dark:text-[#F4F2FA]',
                ]"
                :title="item.title"
              >
                {{ item.title }}
              </p>
              <p class="text-[11px] text-[#6E6885] dark:text-[#9B94B2] truncate">
                {{ item.artist || t('common.unknownArtist') }}
              </p>
            </div>
          </div>

          <div class="flex items-center gap-0.5 shrink-0">
            <!-- Reorder Up / Down Controls -->
            <div
              class="flex items-center opacity-0 group-hover:opacity-100 focus-within:opacity-100 transition-opacity"
            >
              <button
                type="button"
                @click.stop="player.moveQueueItem(idx, idx - 1)"
                :disabled="idx === 0"
                :title="t('queue.moveUp')"
                :aria-label="t('queue.moveUp')"
                class="p-1 rounded-full text-[#6E6885] dark:text-[#9B94B2] hover:text-[#1A162B] dark:hover:text-white disabled:opacity-25 disabled:cursor-not-allowed transition-colors"
              >
                <ChevronUp class="w-3.5 h-3.5" />
              </button>
              <button
                type="button"
                @click.stop="player.moveQueueItem(idx, idx + 1)"
                :disabled="idx === player.queue.length - 1"
                :title="t('queue.moveDown')"
                :aria-label="t('queue.moveDown')"
                class="p-1 rounded-full text-[#6E6885] dark:text-[#9B94B2] hover:text-[#1A162B] dark:hover:text-white disabled:opacity-25 disabled:cursor-not-allowed transition-colors"
              >
                <ChevronDown class="w-3.5 h-3.5" />
              </button>
            </div>

            <span
              v-if="item.duration_text && item.duration_text.trim()"
              class="text-[11px] text-[#6E6885] dark:text-[#9B94B2] tabular-nums px-1"
            >
              {{ item.duration_text }}
            </span>

            <button
              type="button"
              @click.stop="handleOpenMenu($event, item)"
              :title="t('menu.moreOptions')"
              :aria-label="t('menu.moreOptions')"
              class="p-1 rounded-full text-[#6E6885] dark:text-[#9B94B2] hover:text-[#1A162B] dark:hover:text-white hover:bg-black/5 dark:hover:bg-white/10 transition-colors"
            >
              <MoreHorizontal class="w-3.5 h-3.5" />
            </button>

            <button
              v-if="player.queue.length > 1"
              type="button"
              @click.stop="player.removeFromQueue(idx)"
              :title="t('queue.removeFromQueue')"
              :aria-label="t('queue.removeFromQueue')"
              class="p-1 rounded-full text-[#6E6885] hover:text-rose-500 opacity-0 group-hover:opacity-100 focus:opacity-100 transition-opacity"
            >
              <X class="w-3 h-3" />
            </button>
          </div>
        </div>
      </div>

      <!-- Playing Source / Autoplay Footer -->
      <div v-if="player.queue.length > 0" class="p-3.5 pt-2 shrink-0">
        <div
          :class="[
            'p-2.5 rounded-2xl border text-[11px] leading-relaxed flex items-center justify-between gap-2',
            player.autoplayRadio
              ? 'bg-[#22C55E]/10 dark:bg-[#22C55E]/15 border-[#22C55E]/25 text-[#15803D] dark:text-[#86EFAC]'
              : 'bg-[#EDE9F5]/60 dark:bg-[#252038]/60 border-[rgba(120,100,180,0.12)] dark:border-white/[0.06] text-[#6E6885] dark:text-[#9B94B2]',
          ]"
        >
          <span class="truncate">
            <template v-if="player.queueSourceLabel">
              {{ t('queue.playingFrom') }}: <strong>{{ player.queueSourceLabel }}</strong>
            </template>
            <template v-else>
              {{ player.autoplayRadio ? t('player.radioOn') : t('player.radioOff') }}
            </template>
          </span>
          <Radio class="w-3.5 h-3.5 shrink-0" />
        </div>
      </div>
    </template>

    <!-- ==================== TAB 2: LYRICS ==================== -->
    <template v-else-if="player.rightPanelTab === 'lyrics'">
      <div class="px-4 py-2 flex items-center justify-between gap-2 text-xs shrink-0">
        <span
          :class="[
            'inline-flex items-center px-2 py-0.5 rounded-full text-[11px] font-medium truncate',
            player.lyrics?.isSynced
              ? 'bg-[#22C55E]/15 text-[#15803D] dark:text-[#4ADE80]'
              : 'text-[#6E6885] dark:text-[#9B94B2]',
          ]"
        >
          {{
            player.isLoadingLyrics
              ? t('lyrics.loading')
              : player.lyrics?.sourceLabel || t('lyrics.unavailable')
          }}
        </span>
        <button
          v-if="!embedded && player.videoId"
          type="button"
          @click="player.toggleFullscreenPlayer('lyrics')"
          class="text-[#7C5CFC] dark:text-[#B497FF] hover:underline font-medium flex items-center gap-1 shrink-0"
        >
          <Maximize2 class="w-3 h-3" />
          <span>{{ t('lyrics.openFullscreen') }}</span>
        </button>
      </div>

      <div
        v-if="player.isLoadingLyrics"
        class="flex-1 flex flex-col items-center justify-center gap-2 text-[#6E6885] dark:text-[#9B94B2] p-6"
      >
        <Loader2 class="w-5 h-5 animate-spin text-[#7C5CFC]" />
        <span class="text-xs">{{ t('lyrics.loading') }}</span>
      </div>

      <div
        v-else-if="!(player.lyrics?.timedLines?.length)"
        class="flex-1 flex items-center justify-center text-center text-xs text-[#6E6885] dark:text-[#9B94B2] p-6"
      >
        {{ t('lyrics.unavailable') }}
      </div>

      <div v-else class="flex-1 overflow-y-auto px-5 py-4 space-y-3.5">
        <p
          v-if="player.lyrics?.isSynced"
          class="text-[10px] uppercase tracking-wider font-semibold text-[#6E6885]/70 dark:text-[#9B94B2]/60 pb-1"
        >
          {{ t('lyrics.seekHint') }}
        </p>
        <p
          v-for="(line, idx) in player.lyrics?.timedLines || []"
          :key="idx"
          :ref="(el) => setLyricLineRef(el, idx)"
          @click="seekToLyricLine(idx)"
          :class="[
            'group flex items-baseline gap-2 cursor-pointer transition-all duration-300 leading-relaxed',
            idx === activeLyricIndex
              ? 'text-base sm:text-lg font-bold text-[#1A162B] dark:text-white'
              : idx < activeLyricIndex
                ? 'text-xs sm:text-sm font-medium text-[#6E6885]/55 dark:text-[#9B94B2]/45 hover:text-[#1A162B] dark:hover:text-white'
                : 'text-xs sm:text-sm font-medium text-[#6E6885] dark:text-[#9B94B2]/80 hover:text-[#1A162B] dark:hover:text-white',
          ]"
        >
          <span
            v-if="line.timeSecs !== null"
            class="text-[10px] font-normal tabular-nums text-[#6E6885]/60 dark:text-[#9B94B2]/50 opacity-0 group-hover:opacity-100 transition-opacity shrink-0"
          >
            {{ formatTime(line.timeSecs) }}
          </span>
          <span>{{ line.text }}</span>
        </p>
      </div>
    </template>

    <!-- ==================== TAB 3: RELATED ==================== -->
    <template v-else>
      <div class="px-4 py-2 flex items-center justify-between gap-2 text-xs shrink-0">
        <span class="text-[#6E6885] dark:text-[#9B94B2] truncate">
          {{
            player.currentTrackArtist
              ? t('related.similarTo', { artist: player.currentTrackArtist })
              : t('queue.related')
          }}
        </span>
        <button
          type="button"
          @click="player.startRadioFromTrack()"
          :disabled="!player.videoId"
          class="text-[#7C5CFC] dark:text-[#B497FF] hover:underline font-semibold flex items-center gap-1 shrink-0 disabled:opacity-40 disabled:cursor-not-allowed"
        >
          <Radio class="w-3 h-3" />
          <span>{{ t('queue.startRadio') }}</span>
        </button>
      </div>

      <!-- Loading Related Spinner -->
      <div
        v-if="player.isLoadingRelated"
        class="flex-1 flex flex-col items-center justify-center gap-2.5 text-[#6E6885] dark:text-[#9B94B2] p-6"
      >
        <Loader2 class="w-5 h-5 animate-spin text-[#7C5CFC]" />
        <span class="text-xs">{{ t('related.loading') }}</span>
      </div>

      <!-- Empty Related State + Retry -->
      <div
        v-else-if="player.relatedTracks.length === 0"
        class="flex-1 flex flex-col items-center justify-center text-center gap-3 p-6 text-[#6E6885] dark:text-[#9B94B2]"
      >
        <p class="text-xs">{{ t('related.empty') }}</p>
        <button
          v-if="player.videoId"
          type="button"
          @click="player.refreshRelatedTracks(undefined, true)"
          class="inline-flex items-center gap-1.5 px-3.5 py-1.5 rounded-full bg-[#EDE9F5] dark:bg-[#252038] hover:bg-[#E2DCF2] dark:hover:bg-[#2F2946] text-[#1A162B] dark:text-[#F4F2FA] text-xs font-semibold transition-colors"
        >
          <RefreshCw class="w-3.5 h-3.5" />
          <span>{{ t('related.retry') }}</span>
        </button>
      </div>

      <!-- Real Related Tracks List -->
      <div v-else class="flex-1 overflow-y-auto px-3 py-1 space-y-1">
        <div
          v-for="(item, idx) in player.relatedTracks"
          :key="item.video_id + '-rel-' + idx"
          @click="player.playTrackWithRadio(item)"
          @contextmenu.prevent="handleOpenMenu($event, item)"
          class="group flex items-center justify-between gap-2 p-2 rounded-2xl hover:bg-white/70 dark:hover:bg-[#1E1A2D]/70 cursor-pointer transition-all"
        >
          <div class="flex items-center gap-2.5 min-w-0 flex-1">
            <div
              :class="[
                'w-9 h-9 rounded-xl overflow-hidden shrink-0 flex items-center justify-center bg-gradient-to-br shadow-sm',
                getPastelGradient(item.video_id + item.title),
              ]"
            >
              <img
                v-if="item.thumbnail_url && !player.lowRamNoImages"
                :src="item.thumbnail_url"
                :alt="item.title"
                loading="lazy"
                decoding="async"
                class="w-full h-full object-cover"
              />
            </div>

            <div class="min-w-0 flex-1">
              <p
                class="text-xs font-semibold text-[#1A162B] dark:text-[#F4F2FA] truncate"
                :title="item.title"
              >
                {{ item.title }}
              </p>
              <p class="text-[11px] text-[#6E6885] dark:text-[#9B94B2] truncate">
                {{ item.artist || t('common.unknownArtist') }}
              </p>
            </div>
          </div>

          <div class="flex items-center gap-1 shrink-0">
            <span
              v-if="item.duration_text && item.duration_text.trim()"
              class="text-[11px] text-[#6E6885] dark:text-[#9B94B2] tabular-nums pr-0.5"
            >
              {{ item.duration_text }}
            </span>

            <button
              type="button"
              @click.stop="player.addToQueue(item)"
              :title="t('menu.addToQueue')"
              :aria-label="t('menu.addToQueue')"
              class="p-1 rounded-full text-[#6E6885] dark:text-[#9B94B2] hover:text-[#7C5CFC] dark:hover:text-[#B497FF] hover:bg-black/5 dark:hover:bg-white/10 transition-colors"
            >
              <Plus class="w-3.5 h-3.5" />
            </button>

            <button
              type="button"
              @click.stop="handleOpenMenu($event, item)"
              :title="t('menu.moreOptions')"
              :aria-label="t('menu.moreOptions')"
              class="p-1 rounded-full text-[#6E6885] dark:text-[#9B94B2] hover:text-[#1A162B] dark:hover:text-white hover:bg-black/5 dark:hover:bg-white/10 transition-colors"
            >
              <MoreHorizontal class="w-3.5 h-3.5" />
            </button>
          </div>
        </div>
      </div>
    </template>
  </aside>
</template>
