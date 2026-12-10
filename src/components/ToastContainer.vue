<script setup lang="ts">
import { AlertTriangle, CheckCircle2, Info, X } from 'lucide-vue-next'
import { useI18n } from '../i18n'
import { usePlayerStore, type ToastType } from '../stores/player'

const player = usePlayerStore()
const { t } = useI18n()

function getIconClasses(type: ToastType): string {
  switch (type) {
    case 'warning':
      return 'text-amber-500 dark:text-amber-400'
    case 'info':
      return 'text-[#7C5CFC] dark:text-[#B497FF]'
    default:
      return 'text-emerald-500 dark:text-emerald-400'
  }
}

function getBorderClasses(type: ToastType): string {
  switch (type) {
    case 'warning':
      return 'border-amber-500/25 dark:border-amber-400/25'
    case 'info':
      return 'border-[#7C5CFC]/20 dark:border-[#8B6EFF]/25'
    default:
      return 'border-emerald-500/20 dark:border-emerald-400/25'
  }
}
</script>

<template>
  <Teleport to="body">
    <div
      aria-live="polite"
      class="fixed bottom-24 right-4 sm:right-6 z-[90] flex flex-col items-end gap-2 pointer-events-none max-w-[calc(100vw-2rem)]"
    >
      <TransitionGroup name="toast">
        <div
          v-for="toast in player.toasts"
          :key="toast.id"
          role="status"
          :class="[
            'pointer-events-auto flex items-center gap-2.5 pl-3.5 pr-2.5 py-2.5 rounded-2xl bg-white/95 dark:bg-[#1B1D26]/95 backdrop-blur-xl border shadow-xl text-xs font-medium text-[#1A162B] dark:text-[#F4F2FA] max-w-xs sm:max-w-sm',
            getBorderClasses(toast.type),
          ]"
        >
          <CheckCircle2
            v-if="toast.type === 'success'"
            :class="['w-4 h-4 shrink-0', getIconClasses(toast.type)]"
          />
          <AlertTriangle
            v-else-if="toast.type === 'warning'"
            :class="['w-4 h-4 shrink-0', getIconClasses(toast.type)]"
          />
          <Info v-else :class="['w-4 h-4 shrink-0', getIconClasses(toast.type)]" />

          <span class="leading-snug break-words">{{ toast.message }}</span>

          <button
            type="button"
            @click="player.dismissToast(toast.id)"
            :aria-label="t('common.dismiss')"
            class="p-1 rounded-full text-[#6E6885] dark:text-[#9B94B2] hover:text-[#1A162B] dark:hover:text-white hover:bg-black/5 dark:hover:bg-white/10 transition-colors shrink-0"
          >
            <X class="w-3.5 h-3.5" />
          </button>
        </div>
      </TransitionGroup>
    </div>
  </Teleport>
</template>

<style scoped>
.toast-enter-active,
.toast-leave-active {
  transition:
    opacity 0.22s ease,
    transform 0.22s ease;
}

.toast-enter-from {
  opacity: 0;
  transform: translateY(10px) scale(0.96);
}

.toast-leave-to {
  opacity: 0;
  transform: translateX(16px) scale(0.96);
}

.toast-move {
  transition: transform 0.22s ease;
}
</style>
