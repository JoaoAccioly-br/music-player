<script setup lang="ts">
import { computed, nextTick, onUnmounted, ref, watch } from 'vue'
import { Cloud, HardDrive, ListMusic, Loader2, Music2, Plus, X } from 'lucide-vue-next'
import { useI18n } from '../i18n'
import { getPastelGradient, usePlayerStore } from '../stores/player'

const player = usePlayerStore()
const { t } = useI18n()

const titleInputRef = ref<HTMLInputElement | null>(null)
const playlistTitle = ref('')
const syncYoutube = ref(false)
const isSubmitting = ref(false)
const formError = ref<string | null>(null)
const imageFailed = ref(false)

const isOpen = computed(() => player.playlistModal.open)
const pendingTrack = computed(() => player.playlistModal.pendingTrack)
const isAuthenticated = computed(() => player.authStatus.is_authenticated)
const canSubmit = computed(() => playlistTitle.value.trim().length > 0 && !isSubmitting.value)

const pendingTrackGradient = computed(() =>
  pendingTrack.value
    ? getPastelGradient((pendingTrack.value.video_id || '') + (pendingTrack.value.title || ''))
    : ''
)

const showPendingThumb = computed(
  () => Boolean(pendingTrack.value?.thumbnail_url) && !player.lowRamNoImages && !imageFailed.value
)

function closeModal() {
  if (isSubmitting.value) return
  player.closePlaylistModal()
}

function handleKeyDown(event: KeyboardEvent) {
  if (event.key === 'Escape' && isOpen.value) {
    event.preventDefault()
    closeModal()
  }
}

watch(isOpen, async (open) => {
  if (open) {
    playlistTitle.value = ''
    syncYoutube.value = false
    formError.value = null
    imageFailed.value = false
    if (typeof window !== 'undefined') {
      window.addEventListener('keydown', handleKeyDown)
    }
    await nextTick()
    titleInputRef.value?.focus()
  } else if (typeof window !== 'undefined') {
    window.removeEventListener('keydown', handleKeyDown)
  }
})

onUnmounted(() => {
  if (typeof window !== 'undefined') {
    window.removeEventListener('keydown', handleKeyDown)
  }
})

async function handleSubmit() {
  const trimmed = playlistTitle.value.trim()
  if (!trimmed || isSubmitting.value) return

  isSubmitting.value = true
  formError.value = null
  try {
    await player.createPlaylist(
      trimmed,
      isAuthenticated.value && syncYoutube.value,
      pendingTrack.value
    )
    player.closePlaylistModal()
  } catch (err) {
    formError.value = String(err)
  } finally {
    isSubmitting.value = false
  }
}
</script>

<template>
  <Teleport to="body">
    <Transition name="modal-fade">
      <div
        v-if="isOpen"
        @click.self="closeModal"
        class="fixed inset-0 z-[85] bg-black/60 backdrop-blur-md flex items-center justify-center p-4"
      >
        <div
          role="dialog"
          aria-modal="true"
          class="w-full max-w-md rounded-3xl bg-white dark:bg-[#1E1A2D] border border-[rgba(120,100,180,0.16)] dark:border-white/10 shadow-2xl p-6 space-y-5 text-[#1A162B] dark:text-[#F4F2FA]"
        >
          <!-- Modal Header -->
          <div
            class="flex items-center justify-between border-b border-[rgba(120,100,180,0.12)] dark:border-white/[0.08] pb-3.5"
          >
            <div class="flex items-center gap-2.5">
              <div
                class="w-8 h-8 rounded-full bg-gradient-to-br from-[#7C5CFC] to-[#F4A2B8] flex items-center justify-center text-white"
              >
                <ListMusic class="w-4 h-4" />
              </div>
              <h3 class="text-sm sm:text-base font-bold">
                {{ t('library.createPlaylist') }}
              </h3>
            </div>
            <button
              type="button"
              @click="closeModal"
              :aria-label="t('common.close')"
              class="p-1.5 rounded-full text-[#6E6885] dark:text-[#9B94B2] hover:text-[#1A162B] dark:hover:text-white hover:bg-black/5 dark:hover:bg-white/10 transition-colors"
            >
              <X class="w-4 h-4" />
            </button>
          </div>

          <!-- Pending Track Preview Pill -->
          <div
            v-if="pendingTrack"
            class="flex items-center gap-2.5 p-2.5 rounded-2xl bg-[#F7F6FA] dark:bg-[#161321] border border-[rgba(120,100,180,0.12)] dark:border-white/[0.07]"
          >
            <div
              :class="[
                'w-9 h-9 rounded-xl overflow-hidden shrink-0 bg-gradient-to-br flex items-center justify-center',
                pendingTrackGradient,
              ]"
            >
              <img
                v-if="showPendingThumb"
                :src="pendingTrack.thumbnail_url"
                :alt="pendingTrack.title"
                loading="lazy"
                decoding="async"
                @error="imageFailed = true"
                class="w-full h-full object-cover"
              />
              <Music2 v-else class="w-4 h-4 text-[#1A162B]/70" />
            </div>
            <div class="min-w-0 flex-1">
              <p class="text-[10px] font-semibold uppercase tracking-wider text-[#7C5CFC] dark:text-[#B497FF]">
                {{ t('library.willAlsoAdd') }}
              </p>
              <p class="text-xs font-medium truncate">
                {{ pendingTrack.title }} — {{ pendingTrack.artist || t('common.unknownArtist') }}
              </p>
            </div>
          </div>

          <!-- Form -->
          <form @submit.prevent="handleSubmit" class="space-y-4">
            <div class="space-y-1.5">
              <label
                for="playlist-title-input"
                class="block text-xs font-semibold text-[#1A162B] dark:text-[#F4F2FA]"
              >
                {{ t('library.playlistName') }}
              </label>
              <input
                id="playlist-title-input"
                ref="titleInputRef"
                v-model="playlistTitle"
                type="text"
                maxlength="120"
                :placeholder="t('library.playlistNamePlaceholder')"
                class="w-full px-3.5 py-2.5 rounded-2xl bg-[#F7F6FA] dark:bg-[#161321] text-sm text-[#1A162B] dark:text-[#F4F2FA] placeholder-[#9B94B2] border border-[rgba(120,100,180,0.16)] dark:border-white/10 focus:border-[#7C5CFC] focus:outline-none transition-colors"
              />
            </div>

            <!-- Storage Target Toggle (Authenticated) -->
            <div v-if="isAuthenticated" class="space-y-2">
              <p class="text-xs font-semibold text-[#1A162B] dark:text-[#F4F2FA]">
                {{ t('library.playlistType') }}
              </p>
              <div class="grid grid-cols-1 sm:grid-cols-2 gap-2.5">
                <button
                  type="button"
                  @click="syncYoutube = false"
                  :class="[
                    'p-3 rounded-2xl border text-left transition-all flex flex-col gap-1',
                    !syncYoutube
                      ? 'bg-[#7C5CFC]/10 dark:bg-[#8B6EFF]/15 border-[#7C5CFC] dark:border-[#8B6EFF]'
                      : 'bg-[#F7F6FA] dark:bg-[#161321] border-[rgba(120,100,180,0.12)] dark:border-white/[0.07] hover:border-[#7C5CFC]/40',
                  ]"
                >
                  <div class="flex items-center gap-2 text-xs font-semibold">
                    <HardDrive class="w-3.5 h-3.5 text-[#7C5CFC] dark:text-[#B497FF]" />
                    <span>{{ t('library.localPlaylist') }}</span>
                  </div>
                  <p class="text-[11px] text-[#6E6885] dark:text-[#9B94B2] leading-snug">
                    {{ t('library.localPlaylistDesc') }}
                  </p>
                </button>

                <button
                  type="button"
                  @click="syncYoutube = true"
                  :class="[
                    'p-3 rounded-2xl border text-left transition-all flex flex-col gap-1',
                    syncYoutube
                      ? 'bg-[#7C5CFC]/10 dark:bg-[#8B6EFF]/15 border-[#7C5CFC] dark:border-[#8B6EFF]'
                      : 'bg-[#F7F6FA] dark:bg-[#161321] border-[rgba(120,100,180,0.12)] dark:border-white/[0.07] hover:border-[#7C5CFC]/40',
                  ]"
                >
                  <div class="flex items-center gap-2 text-xs font-semibold">
                    <Cloud class="w-3.5 h-3.5 text-[#7C5CFC] dark:text-[#B497FF]" />
                    <span>{{ t('library.syncYoutube') }}</span>
                  </div>
                  <p class="text-[11px] text-[#6E6885] dark:text-[#9B94B2] leading-snug">
                    {{ t('library.syncYoutubeDesc') }}
                  </p>
                </button>
              </div>
            </div>

            <!-- Guest Local Hint -->
            <div
              v-else
              class="flex items-start gap-2.5 p-3 rounded-2xl bg-[#F7F6FA] dark:bg-[#161321] border border-[rgba(120,100,180,0.12)] dark:border-white/[0.07] text-[11px] text-[#6E6885] dark:text-[#9B94B2]"
            >
              <HardDrive class="w-4 h-4 shrink-0 text-[#7C5CFC] dark:text-[#B497FF] mt-0.5" />
              <p class="leading-relaxed">{{ t('library.guestLocalHint') }}</p>
            </div>

            <p v-if="formError" class="text-xs text-rose-500 font-medium">
              {{ formError }}
            </p>

            <!-- Action Buttons -->
            <div class="flex items-center justify-end gap-2.5 pt-1">
              <button
                type="button"
                @click="closeModal"
                :disabled="isSubmitting"
                class="px-4 py-2 rounded-full bg-[#EDE9F5] dark:bg-[#252038] hover:bg-[#E2DCF2] dark:hover:bg-[#2F2946] text-xs font-semibold text-[#1A162B] dark:text-[#F4F2FA] transition-colors disabled:opacity-50"
              >
                {{ t('library.cancel') }}
              </button>
              <button
                type="submit"
                :disabled="!canSubmit"
                class="inline-flex items-center gap-1.5 px-5 py-2 rounded-full bg-[#7C5CFC] hover:bg-[#6D4AFF] text-white text-xs font-semibold shadow-md shadow-[#7C5CFC]/25 transition-colors disabled:opacity-50 disabled:cursor-not-allowed"
              >
                <Loader2 v-if="isSubmitting" class="w-3.5 h-3.5 animate-spin" />
                <Plus v-else class="w-3.5 h-3.5" />
                <span>{{ isSubmitting ? t('library.creating') : t('library.create') }}</span>
              </button>
            </div>
          </form>
        </div>
      </div>
    </Transition>
  </Teleport>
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
