<script setup lang="ts">
import { computed, nextTick, onUnmounted, ref, watch } from 'vue'
import { Check } from 'lucide-vue-next'
import { useI18n } from '../i18n'
import { formatTime, usePlayerStore } from '../stores/player'

const props = withDefaults(
  defineProps<{
    open: boolean
    anchorEl: HTMLElement | null
    placement?: 'top' | 'bottom'
    align?: 'left' | 'center' | 'right'
    surface?: 'dark' | 'adaptive'
  }>(),
  {
    placement: 'top',
    align: 'right',
    surface: 'adaptive',
  }
)

const emit = defineEmits<{
  (e: 'close'): void
  (e: 'select', minutes: number | null): void
}>()

const player = usePlayerStore()
const { t } = useI18n()

const menuRef = ref<HTMLElement | null>(null)
const posX = ref(12)
const posY = ref(12)

const sleepOptions: Array<number | null> = [null, 15, 30, 45, 60]

const remainingText = computed(() => {
  if (player.sleepTimerRemainingSecs === null) return null
  return t('player.sleepTimerRemaining', { time: formatTime(player.sleepTimerRemainingSecs) })
})

const containerSurfaceClass = computed(() =>
  props.surface === 'dark'
    ? 'bg-[#1B172B] border border-white/15 text-[#F4F2FA] shadow-2xl'
    : 'bg-white dark:bg-[#1B172B] border border-[rgba(120,100,180,0.2)] dark:border-white/15 text-[#1A162B] dark:text-[#F4F2FA] shadow-2xl'
)

const headerTextClass = computed(() =>
  props.surface === 'dark' ? 'text-[#A89FC4]' : 'text-[#6E6885] dark:text-[#A89FC4]'
)

const remainingBadgeClass = computed(() =>
  props.surface === 'dark'
    ? 'text-[#C4B5FD]'
    : 'text-[#7C5CFC] dark:text-[#C4B5FD]'
)

function optionButtonClass(mins: number | null) {
  const isOffActive = mins === null && player.sleepTimerRemainingSecs === null
  if (props.surface === 'dark') {
    return isOffActive
      ? 'bg-[#8B6EFF]/25 text-[#DDD6FE] font-semibold'
      : 'text-[#F4F2FA] hover:bg-white/10'
  }
  return isOffActive
    ? 'bg-[#7C5CFC]/15 dark:bg-[#8B6EFF]/25 text-[#6D4AFF] dark:text-[#DDD6FE] font-semibold'
    : 'text-[#1A162B] dark:text-[#F4F2FA] hover:bg-black/5 dark:hover:bg-white/10'
}

function updatePosition() {
  if (typeof window === 'undefined' || !props.anchorEl) return

  const gap = 10
  const margin = 12
  const anchorRect = props.anchorEl.getBoundingClientRect()
  const menuRect = menuRef.value?.getBoundingClientRect()
  const menuW = menuRect && menuRect.width > 0 ? menuRect.width : 176
  const menuH = menuRect && menuRect.height > 0 ? menuRect.height : 220

  let rawLeft: number
  if (props.align === 'left') {
    rawLeft = anchorRect.left
  } else if (props.align === 'center') {
    rawLeft = anchorRect.left + anchorRect.width / 2 - menuW / 2
  } else {
    rawLeft = anchorRect.right - menuW
  }

  let rawTop: number
  if (props.placement === 'bottom') {
    rawTop = anchorRect.bottom + gap
    if (
      rawTop + menuH > window.innerHeight - margin &&
      anchorRect.top - gap - menuH >= margin
    ) {
      rawTop = anchorRect.top - menuH - gap
    }
  } else {
    rawTop = anchorRect.top - menuH - gap
    if (
      rawTop < margin &&
      anchorRect.bottom + gap + menuH <= window.innerHeight - margin
    ) {
      rawTop = anchorRect.bottom + gap
    }
  }

  const maxX = Math.max(margin, window.innerWidth - menuW - margin)
  const maxY = Math.max(margin, window.innerHeight - menuH - margin)

  posX.value = Math.round(Math.min(Math.max(margin, rawLeft), maxX))
  posY.value = Math.round(Math.min(Math.max(margin, rawTop), maxY))
}

function handlePointerDown(event: PointerEvent) {
  if (!props.open) return
  const target = event.target as Node | null
  if (target) {
    if (menuRef.value && menuRef.value.contains(target)) return
    if (props.anchorEl && props.anchorEl.contains(target)) return
  }
  emit('close')
}

function handleKeyDown(event: KeyboardEvent) {
  if (event.key === 'Escape' && props.open) {
    event.preventDefault()
    event.stopPropagation()
    emit('close')
  }
}

function handleWindowDismiss() {
  if (props.open) {
    emit('close')
  }
}

function attachGlobalListeners() {
  if (typeof window === 'undefined') return
  window.addEventListener('pointerdown', handlePointerDown, true)
  window.addEventListener('keydown', handleKeyDown, true)
  window.addEventListener('resize', handleWindowDismiss)
  window.addEventListener('blur', handleWindowDismiss)
}

function detachGlobalListeners() {
  if (typeof window === 'undefined') return
  window.removeEventListener('pointerdown', handlePointerDown, true)
  window.removeEventListener('keydown', handleKeyDown, true)
  window.removeEventListener('resize', handleWindowDismiss)
  window.removeEventListener('blur', handleWindowDismiss)
}

watch(
  () => [props.open, props.anchorEl, props.placement, props.align] as const,
  async ([isOpen]) => {
    if (isOpen) {
      updatePosition()
      attachGlobalListeners()
      await nextTick()
      updatePosition()
    } else {
      detachGlobalListeners()
    }
  },
  { immediate: true }
)

onUnmounted(() => {
  detachGlobalListeners()
})

function handleSelectOption(minutes: number | null) {
  emit('select', minutes)
}
</script>

<template>
  <Teleport to="body">
    <Transition name="sleep-popover">
      <div
        v-if="open"
        ref="menuRef"
        role="menu"
        :aria-label="t('player.sleepTimer')"
        :style="{ left: `${posX}px`, top: `${posY}px` }"
        :class="[
          'fixed z-[95] w-44 max-w-[calc(100vw-24px)] rounded-2xl p-1.5 select-none',
          containerSurfaceClass,
        ]"
      >
        <div class="px-2.5 pt-1 pb-1.5">
          <p :class="['text-[10px] font-bold uppercase tracking-wider', headerTextClass]">
            {{ t('player.sleepTimer') }}
          </p>
          <p
            v-if="remainingText"
            :class="['text-[11px] font-semibold tabular-nums mt-0.5', remainingBadgeClass]"
          >
            {{ remainingText }}
          </p>
        </div>

        <button
          v-for="mins in sleepOptions"
          :key="String(mins)"
          type="button"
          role="menuitem"
          @click="handleSelectOption(mins)"
          :class="[
            'w-full text-left px-2.5 py-1.5 rounded-xl text-xs font-medium transition-colors flex items-center justify-between gap-2',
            optionButtonClass(mins),
          ]"
        >
          <span>
            {{
              mins === null
                ? t('player.sleepTimerOff')
                : t('player.sleepTimerMinutes', { mins })
            }}
          </span>
          <Check
            v-if="mins === null && player.sleepTimerRemainingSecs === null"
            class="w-3.5 h-3.5 shrink-0"
          />
        </button>
      </div>
    </Transition>
  </Teleport>
</template>

<style scoped>
.sleep-popover-enter-active,
.sleep-popover-leave-active {
  transition:
    opacity 0.14s ease,
    transform 0.14s ease;
}

.sleep-popover-enter-from,
.sleep-popover-leave-to {
  opacity: 0;
  transform: scale(0.96) translateY(-4px);
}
</style>
