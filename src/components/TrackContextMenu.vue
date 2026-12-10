<script setup lang="ts">
import { computed, nextTick, onUnmounted, ref, watch } from 'vue'
import {
  ChevronDown,
  ChevronRight,
  Cloud,
  HardDrive,
  Heart,
  Link2,
  ListMusic,
  ListPlus,
  ListStart,
  Play,
  Plus,
  Radio,
  Search,
} from 'lucide-vue-next'
import { useI18n } from '../i18n'
import { getPastelGradient, usePlayerStore, type PlaylistItem } from '../stores/player'
import { isValidArtistName } from '../utils/searchArtists'

const player = usePlayerStore()
const { t } = useI18n()

const menuRef = ref<HTMLElement | null>(null)
const showPlaylistsSubmenu = ref(false)
const imageFailed = ref(false)
const posX = ref(12)
const posY = ref(12)

const isOpen = computed(() => player.contextMenu.open && Boolean(player.contextMenu.track))
const track = computed(() => player.contextMenu.track)
const isLiked = computed(() => (track.value ? player.isTrackLiked(track.value.video_id) : false))
const gradientClass = computed(() =>
  track.value ? getPastelGradient((track.value.video_id || '') + (track.value.title || '')) : ''
)
const showThumbnail = computed(
  () => Boolean(track.value?.thumbnail_url) && !player.lowRamNoImages && !imageFailed.value
)

const availablePlaylists = computed<PlaylistItem[]>(() =>
  player.userPlaylists.filter((pl) => pl.playlist_id.toUpperCase() !== 'VLLM')
)

const canSearchArtist = computed(() => isValidArtistName(track.value?.artist))

function clampPosition(rawX: number, rawY: number) {
  if (typeof window === 'undefined') return
  const margin = 12
  const rect = menuRef.value?.getBoundingClientRect()
  const menuW = rect?.width && rect.width > 0 ? rect.width : 256
  const menuH = rect?.height && rect.height > 0 ? rect.height : 360

  const maxX = Math.max(margin, window.innerWidth - menuW - margin)
  const maxY = Math.max(margin, window.innerHeight - menuH - margin)

  posX.value = Math.min(Math.max(margin, rawX), maxX)
  posY.value = Math.min(Math.max(margin, rawY), maxY)
}

function handlePointerDown(event: PointerEvent) {
  if (!isOpen.value) return
  const target = event.target as Node | null
  if (menuRef.value && target && menuRef.value.contains(target)) {
    return
  }
  player.closeContextMenu()
}

function handleKeyDown(event: KeyboardEvent) {
  if (event.key === 'Escape' && isOpen.value) {
    event.preventDefault()
    player.closeContextMenu()
  }
}

function handleWindowDismiss() {
  if (isOpen.value) {
    player.closeContextMenu()
  }
}

function attachGlobalListeners() {
  if (typeof window === 'undefined') return
  window.addEventListener('pointerdown', handlePointerDown, true)
  window.addEventListener('keydown', handleKeyDown)
  window.addEventListener('blur', handleWindowDismiss)
  window.addEventListener('resize', handleWindowDismiss)
}

function detachGlobalListeners() {
  if (typeof window === 'undefined') return
  window.removeEventListener('pointerdown', handlePointerDown, true)
  window.removeEventListener('keydown', handleKeyDown)
  window.removeEventListener('blur', handleWindowDismiss)
  window.removeEventListener('resize', handleWindowDismiss)
}

watch(
  () => [player.contextMenu.open, player.contextMenu.x, player.contextMenu.y, player.contextMenu.track?.video_id] as const,
  async ([open, x, y]) => {
    imageFailed.value = false
    showPlaylistsSubmenu.value = false
    if (open) {
      clampPosition(x, y)
      attachGlobalListeners()
      if (availablePlaylists.value.length === 0 && player.isTauriConnected) {
        player.loadUserPlaylists()
      }
      await nextTick()
      clampPosition(x, y)
    } else {
      detachGlobalListeners()
    }
  }
)

watch(showPlaylistsSubmenu, async () => {
  if (!isOpen.value) return
  await nextTick()
  clampPosition(posX.value, posY.value)
})

onUnmounted(() => {
  detachGlobalListeners()
})

function handlePlayNow() {
  if (!track.value) return
  const target = track.value
  player.closeContextMenu()
  player.playTrackWithRadio(target)
}

function handlePlayNext() {
  if (!track.value) return
  const target = track.value
  player.closeContextMenu()
  player.playNextInQueue(target)
}

function handleAddToQueue() {
  if (!track.value) return
  const target = track.value
  player.closeContextMenu()
  player.addToQueue(target)
}

function handleStartRadio() {
  if (!track.value) return
  const target = track.value
  player.closeContextMenu()
  player.playTrackWithRadio(target)
}

function handleToggleLike() {
  if (!track.value) return
  const target = track.value
  player.closeContextMenu()
  player.toggleLikeTrack(target)
}

function handleTogglePlaylists() {
  showPlaylistsSubmenu.value = !showPlaylistsSubmenu.value
  if (showPlaylistsSubmenu.value && availablePlaylists.value.length === 0 && player.isTauriConnected) {
    player.loadUserPlaylists()
  }
}

function handleAddToPlaylist(playlist: PlaylistItem) {
  if (!track.value) return
  const target = track.value
  player.closeContextMenu()
  player.addTrackToPlaylist(playlist.playlist_id, target, playlist.title)
}

function handleNewPlaylist() {
  if (!track.value) return
  const target = track.value
  player.closeContextMenu()
  player.openPlaylistModal(target)
}

function handleSearchArtist() {
  const artist = track.value?.artist?.trim() ?? ''
  if (!isValidArtistName(artist)) return
  player.closeContextMenu()
  player.requestArtistSearch(artist)
}

function handleCopyLink() {
  if (!track.value) return
  const target = track.value
  player.closeContextMenu()
  player.copyTrackLink(target)
}
</script>

<template>
  <Teleport to="body">
    <Transition name="ctx-menu">
      <div
        v-if="isOpen && track"
        ref="menuRef"
        role="menu"
        :style="{ left: `${posX}px`, top: `${posY}px` }"
        class="fixed z-[95] w-64 max-w-[calc(100vw-24px)] bg-white/95 dark:bg-[#1B1D26]/95 backdrop-blur-xl border border-black/10 dark:border-white/10 shadow-2xl rounded-2xl p-1.5 text-[#1A162B] dark:text-[#F4F2FA] select-none"
        @contextmenu.prevent
      >
        <!-- Compact Track Header -->
        <div
          class="flex items-center gap-2.5 px-2.5 py-2 mb-1 rounded-xl bg-black/[0.03] dark:bg-white/[0.04]"
        >
          <div
            :class="[
              'w-9 h-9 rounded-lg overflow-hidden shrink-0 bg-gradient-to-br flex items-center justify-center shadow-sm',
              gradientClass,
            ]"
          >
            <img
              v-if="showThumbnail"
              :src="track.thumbnail_url"
              :alt="track.title"
              loading="lazy"
              decoding="async"
              @error="imageFailed = true"
              class="w-full h-full object-cover"
            />
          </div>
          <div class="min-w-0 flex-1">
            <p class="text-xs font-semibold truncate leading-tight" :title="track.title">
              {{ track.title }}
            </p>
            <p
              class="text-[11px] text-[#6E6885] dark:text-[#9B94B2] truncate mt-0.5"
              :title="track.artist"
            >
              {{ track.artist || t('common.unknownArtist') }}
            </p>
          </div>
        </div>

        <!-- Playback Actions -->
        <button
          type="button"
          role="menuitem"
          @click="handlePlayNow"
          class="w-full flex items-center gap-2.5 px-2.5 py-2 rounded-xl text-xs font-medium hover:bg-[#7C5CFC]/10 dark:hover:bg-[#8B6EFF]/15 hover:text-[#7C5CFC] dark:hover:text-[#C4B5FD] transition-colors text-left"
        >
          <Play class="w-3.5 h-3.5 shrink-0 fill-current" />
          <span class="truncate">{{ t('menu.playNow') }}</span>
        </button>

        <button
          type="button"
          role="menuitem"
          @click="handlePlayNext"
          class="w-full flex items-center gap-2.5 px-2.5 py-2 rounded-xl text-xs font-medium hover:bg-black/5 dark:hover:bg-white/[0.08] transition-colors text-left"
        >
          <ListStart class="w-3.5 h-3.5 shrink-0 text-[#6E6885] dark:text-[#9B94B2]" />
          <span class="truncate">{{ t('menu.playNext') }}</span>
        </button>

        <button
          type="button"
          role="menuitem"
          @click="handleAddToQueue"
          class="w-full flex items-center gap-2.5 px-2.5 py-2 rounded-xl text-xs font-medium hover:bg-black/5 dark:hover:bg-white/[0.08] transition-colors text-left"
        >
          <ListPlus class="w-3.5 h-3.5 shrink-0 text-[#6E6885] dark:text-[#9B94B2]" />
          <span class="truncate">{{ t('menu.addToQueue') }}</span>
        </button>

        <button
          type="button"
          role="menuitem"
          @click="handleStartRadio"
          class="w-full flex items-center gap-2.5 px-2.5 py-2 rounded-xl text-xs font-medium hover:bg-black/5 dark:hover:bg-white/[0.08] transition-colors text-left"
        >
          <Radio class="w-3.5 h-3.5 shrink-0 text-[#7C5CFC] dark:text-[#B497FF]" />
          <span class="truncate">{{ t('menu.startRadio') }}</span>
        </button>

        <div class="my-1 border-t border-black/[0.07] dark:border-white/[0.08]" />

        <!-- Library Actions -->
        <button
          type="button"
          role="menuitem"
          @click="handleToggleLike"
          class="w-full flex items-center gap-2.5 px-2.5 py-2 rounded-xl text-xs font-medium hover:bg-black/5 dark:hover:bg-white/[0.08] transition-colors text-left"
        >
          <Heart
            :class="[
              'w-3.5 h-3.5 shrink-0',
              isLiked ? 'text-[#EC4899] fill-current' : 'text-[#6E6885] dark:text-[#9B94B2]',
            ]"
          />
          <span class="truncate">
            {{ isLiked ? t('menu.removeFromLiked') : t('menu.like') }}
          </span>
        </button>

        <!-- Add to Playlist Expandable Submenu -->
        <div>
          <button
            type="button"
            role="menuitem"
            :aria-expanded="showPlaylistsSubmenu"
            @click="handleTogglePlaylists"
            class="w-full flex items-center justify-between gap-2 px-2.5 py-2 rounded-xl text-xs font-medium hover:bg-black/5 dark:hover:bg-white/[0.08] transition-colors text-left"
          >
            <span class="flex items-center gap-2.5 min-w-0">
              <ListMusic class="w-3.5 h-3.5 shrink-0 text-[#6E6885] dark:text-[#9B94B2]" />
              <span class="truncate">{{ t('menu.addToPlaylist') }}</span>
            </span>
            <ChevronDown
              v-if="showPlaylistsSubmenu"
              class="w-3.5 h-3.5 shrink-0 text-[#6E6885] dark:text-[#9B94B2]"
            />
            <ChevronRight
              v-else
              class="w-3.5 h-3.5 shrink-0 text-[#6E6885] dark:text-[#9B94B2]"
            />
          </button>

          <div
            v-if="showPlaylistsSubmenu"
            class="mt-1 ml-2 pl-2 border-l border-black/10 dark:border-white/10 space-y-0.5 max-h-44 overflow-y-auto"
          >
            <button
              type="button"
              role="menuitem"
              @click="handleNewPlaylist"
              class="w-full flex items-center gap-2 px-2 py-1.5 rounded-lg text-xs font-semibold text-[#7C5CFC] dark:text-[#B497FF] hover:bg-[#7C5CFC]/10 dark:hover:bg-[#8B6EFF]/15 transition-colors text-left"
            >
              <Plus class="w-3.5 h-3.5 shrink-0" />
              <span class="truncate">{{ t('menu.newPlaylist') }}</span>
            </button>

            <p
              v-if="availablePlaylists.length === 0"
              class="px-2 py-1.5 text-[11px] text-[#6E6885] dark:text-[#9B94B2]"
            >
              {{ t('menu.noPlaylists') }}
            </p>

            <button
              v-for="pl in availablePlaylists"
              :key="pl.playlist_id"
              type="button"
              role="menuitem"
              @click="handleAddToPlaylist(pl)"
              class="w-full flex items-center gap-2 px-2 py-1.5 rounded-lg text-xs hover:bg-black/5 dark:hover:bg-white/[0.08] transition-colors text-left"
              :title="pl.title"
            >
              <HardDrive
                v-if="pl.playlist_id.startsWith('LOCAL_')"
                class="w-3 h-3 shrink-0 text-[#7C5CFC] dark:text-[#B497FF]"
              />
              <Cloud
                v-else
                class="w-3 h-3 shrink-0 text-[#6E6885] dark:text-[#9B94B2]"
              />
              <span class="truncate flex-1">{{ pl.title }}</span>
            </button>
          </div>
        </div>

        <div class="my-1 border-t border-black/[0.07] dark:border-white/[0.08]" />

        <!-- Discovery & Share Actions -->
        <button
          v-if="canSearchArtist"
          type="button"
          role="menuitem"
          @click="handleSearchArtist"
          class="w-full flex items-center gap-2.5 px-2.5 py-2 rounded-xl text-xs font-medium hover:bg-black/5 dark:hover:bg-white/[0.08] transition-colors text-left"
        >
          <Search class="w-3.5 h-3.5 shrink-0 text-[#6E6885] dark:text-[#9B94B2]" />
          <span class="truncate">{{ t('menu.searchArtist') }}</span>
        </button>

        <button
          type="button"
          role="menuitem"
          @click="handleCopyLink"
          class="w-full flex items-center gap-2.5 px-2.5 py-2 rounded-xl text-xs font-medium hover:bg-black/5 dark:hover:bg-white/[0.08] transition-colors text-left"
        >
          <Link2 class="w-3.5 h-3.5 shrink-0 text-[#6E6885] dark:text-[#9B94B2]" />
          <span class="truncate">{{ t('menu.copyLink') }}</span>
        </button>
      </div>
    </Transition>
  </Teleport>
</template>

<style scoped>
.ctx-menu-enter-active,
.ctx-menu-leave-active {
  transition:
    opacity 0.14s ease,
    transform 0.14s ease;
}

.ctx-menu-enter-from,
.ctx-menu-leave-to {
  opacity: 0;
  transform: scale(0.96) translateY(-4px);
}
</style>
