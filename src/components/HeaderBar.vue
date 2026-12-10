<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import {
  BarChart3,
  Image as ImageIcon,
  ImageOff,
  Moon,
  Play,
  Search,
  Sun,
  X,
} from 'lucide-vue-next'
import { useI18n, type TranslationKey } from '../i18n'
import { usePlayerStore } from '../stores/player'

export type MainTab = 'home' | 'explore' | 'library' | 'liked' | 'stats'

const props = defineProps<{
  activeTab: MainTab
  searchQuery: string
  isSearchActive?: boolean
}>()

const emit = defineEmits<{
  (e: 'change-tab', tab: MainTab): void
  (e: 'search', query: string): void
  (e: 'clear-search'): void
  (e: 'open-auth'): void
}>()

const player = usePlayerStore()
const { t } = useI18n()

const localQuery = ref(props.searchQuery)
const searchInputRef = ref<HTMLInputElement | null>(null)

watch(
  () => props.searchQuery,
  (newVal) => {
    localQuery.value = newVal
  }
)

const navItems: Array<{ id: MainTab; labelKey: TranslationKey; isStats?: boolean }> = [
  { id: 'home', labelKey: 'nav.home' },
  { id: 'explore', labelKey: 'nav.explore' },
  { id: 'library', labelKey: 'nav.library' },
  { id: 'liked', labelKey: 'nav.liked' },
  { id: 'stats', labelKey: 'nav.stats', isStats: true },
]

const accountInitial = computed(() => {
  if (!player.authStatus.is_authenticated) {
    return t('greeting.guest').charAt(0).toUpperCase() || 'G'
  }
  const hint = (player.authStatus.account_hint || '').trim()
  if (hint && hint !== 'Não conectado' && !hint.includes('SAPISID')) {
    return hint.charAt(0).toUpperCase()
  }
  return 'U'
})

const lowRamTooltip = computed(() => {
  const modeLabel = player.lowRamNoImages ? t('header.lowRamOn') : t('header.lowRamOff')
  return `${modeLabel} • ${t('player.ramBuffer')}: ${player.bufferSizeMb.toFixed(1)} MB`
})

function focusSearch() {
  searchInputRef.value?.focus()
  searchInputRef.value?.select()
}

defineExpose({ focusSearch })

function onSubmit() {
  const q = localQuery.value.trim()
  if (!q) {
    emit('clear-search')
    return
  }
  emit('search', q)
}

function handleClearSearch() {
  localQuery.value = ''
  emit('clear-search')
}

function handleLogoClick() {
  localQuery.value = ''
  emit('clear-search')
  emit('change-tab', 'home')
}
</script>

<template>
  <header
    class="min-h-16 px-3 sm:px-5 lg:px-8 py-2 flex flex-wrap md:flex-nowrap items-center justify-between gap-2 lg:gap-3 shrink-0 z-20 transition-colors duration-200 border-b border-[rgba(120,100,180,0.1)] dark:border-white/[0.06] bg-[#F7F6FA]/85 dark:bg-[#12101B]/85 backdrop-blur-xl"
  >
    <!-- Left: Unified Brand Logo -->
    <button
      type="button"
      @click="handleLogoClick"
      class="flex items-center gap-2 group focus:outline-none shrink-0"
    >
      <div
        class="w-8 h-8 rounded-full bg-gradient-to-br from-[#8B6EFF] via-[#B497FF] to-[#F4A2B8] flex items-center justify-center shadow-sm group-hover:scale-105 transition-transform"
      >
        <div class="w-4 h-4 rounded-full bg-white/90 flex items-center justify-center">
          <Play class="w-2.5 h-2.5 text-[#6D4AFF] fill-current ml-0.5" />
        </div>
      </div>
      <span
        class="hidden xl:inline font-bold text-base tracking-tight text-[#1A162B] dark:text-[#F4F2FA]"
      >
        Music
      </span>
    </button>

    <!-- Center: Pill Navigation -->
    <nav
      :aria-label="t('nav.home')"
      class="order-3 md:order-2 w-full md:w-auto flex items-center justify-center overflow-x-auto p-1 rounded-full bg-[#EDE9F5]/90 dark:bg-[#1E1A2D]/95 border border-[rgba(120,100,180,0.12)] dark:border-white/[0.07] shadow-sm shrink-0"
    >
      <button
        v-for="item in navItems"
        :key="item.id"
        type="button"
        @click="emit('change-tab', item.id)"
        :class="[
          'inline-flex items-center gap-1.5 px-2.5 lg:px-3.5 py-1.5 rounded-full text-[11px] lg:text-xs font-semibold whitespace-nowrap transition-all duration-150',
          activeTab === item.id && !isSearchActive
            ? 'bg-white dark:bg-[#2C2640] text-[#1A162B] dark:text-[#F4F2FA] shadow-sm'
            : 'text-[#6E6885] dark:text-[#9B94B2] hover:text-[#1A162B] dark:hover:text-[#F4F2FA]',
        ]"
      >
        <BarChart3 v-if="item.isStats" class="w-3.5 h-3.5 shrink-0" />
        <span>{{ t(item.labelKey) }}</span>
      </button>
    </nav>

    <!-- Right: Search Pill + Low-RAM + Language (EN/PT) + Theme Toggle + Avatar -->
    <div class="order-2 md:order-3 flex items-center gap-1.5 lg:gap-2 min-w-0 shrink">
      <!-- Search Bar -->
      <form @submit.prevent="onSubmit" class="relative flex items-center min-w-0 flex-1 md:flex-initial">
        <Search
          class="w-3.5 h-3.5 text-[#6E6885] dark:text-[#9B94B2] absolute left-3 pointer-events-none"
        />
        <input
          ref="searchInputRef"
          v-model="localQuery"
          type="text"
          :placeholder="t('search.placeholder')"
          class="w-full min-w-[110px] md:w-32 lg:w-44 xl:w-56 md:focus:w-44 lg:focus:w-56 xl:focus:w-68 h-8 lg:h-9 pl-8 pr-7 rounded-full text-xs font-medium bg-white/90 dark:bg-[#1E1A2D] text-[#1A162B] dark:text-[#F4F2FA] placeholder-[#6E6885] dark:placeholder-[#9B94B2] border border-[rgba(120,100,180,0.14)] dark:border-white/[0.08] focus:border-[#7C5CFC] dark:focus:border-[#8B6EFF] focus:outline-none shadow-sm transition-all duration-200"
        />
        <button
          v-if="localQuery"
          type="button"
          @click="handleClearSearch"
          :title="t('search.clear')"
          :aria-label="t('search.clear')"
          class="absolute right-2 p-0.5 rounded-full text-[#6E6885] dark:text-[#9B94B2] hover:text-[#1A162B] dark:hover:text-white transition-colors"
        >
          <X class="w-3.5 h-3.5" />
        </button>
        <span
          v-else
          class="hidden lg:inline-block absolute right-2.5 text-[10px] font-medium text-[#9B94B2] dark:text-[#6E6885] pointer-events-none"
        >
          /
        </span>
      </form>

      <!-- Low-RAM Mode (Images On/Off) + RAM Buffer Tooltip -->
      <button
        type="button"
        @click="player.toggleLowRamImages()"
        :title="lowRamTooltip"
        :aria-label="t('header.lowRamTitle')"
        :class="[
          'w-8 h-8 lg:w-9 lg:h-9 rounded-full flex items-center justify-center border transition-all shrink-0',
          player.lowRamNoImages
            ? 'bg-[#7C5CFC]/15 border-[#7C5CFC]/40 text-[#7C5CFC] dark:text-[#B497FF]'
            : 'bg-white/90 dark:bg-[#1E1A2D] border-[rgba(120,100,180,0.14)] dark:border-white/[0.08] text-[#6E6885] dark:text-[#9B94B2] hover:text-[#1A162B] dark:hover:text-[#F4F2FA]',
        ]"
      >
        <ImageOff v-if="player.lowRamNoImages" class="w-3.5 h-3.5 lg:w-4 lg:h-4" />
        <ImageIcon v-else class="w-3.5 h-3.5 lg:w-4 lg:h-4" />
      </button>

      <!-- Language Toggle Button (EN / PT) -->
      <button
        type="button"
        @click="player.toggleLanguage()"
        :title="t('header.switchLanguage')"
        :aria-label="t('header.switchLanguage')"
        class="h-8 lg:h-9 px-2.5 rounded-full flex items-center justify-center bg-white/90 dark:bg-[#1E1A2D] border border-[rgba(120,100,180,0.14)] dark:border-white/[0.08] text-[11px] font-bold tracking-wide text-[#6E6885] dark:text-[#C4B5FD] hover:text-[#1A162B] dark:hover:text-white shadow-sm transition-all hover:scale-105 shrink-0"
      >
        {{ player.language.toUpperCase() }}
      </button>

      <!-- Theme Toggle Button (Moon / Sun) -->
      <button
        type="button"
        @click="player.toggleTheme()"
        :title="player.theme === 'dark' ? t('header.themeLight') : t('header.themeDark')"
        :aria-label="t('header.toggleTheme')"
        class="w-8 h-8 lg:w-9 lg:h-9 rounded-full flex items-center justify-center bg-white/90 dark:bg-[#1E1A2D] border border-[rgba(120,100,180,0.14)] dark:border-white/[0.08] text-[#6E6885] dark:text-[#9B94B2] hover:text-[#1A162B] dark:hover:text-[#F4F2FA] shadow-sm transition-all hover:scale-105 shrink-0"
      >
        <Moon v-if="player.theme === 'light'" class="w-3.5 h-3.5 lg:w-4 lg:h-4" />
        <Sun v-else class="w-3.5 h-3.5 lg:w-4 lg:h-4 text-[#FDEBC8]" />
      </button>

      <!-- User Avatar / Google Auth Trigger -->
      <button
        type="button"
        @click="emit('open-auth')"
        :title="
          player.authStatus.is_authenticated
            ? t('auth.connected', { hint: player.authStatus.account_hint })
            : t('header.connectGoogle')
        "
        :aria-label="t('header.connectGoogle')"
        class="relative w-8 h-8 lg:w-9 lg:h-9 rounded-full bg-gradient-to-br from-[#F7C6D0] via-[#E5C6FF] to-[#C9D6FF] text-[#1A162B] font-bold text-xs flex items-center justify-center shadow-sm hover:scale-105 transition-transform border border-white/60 dark:border-white/15 shrink-0"
      >
        <span>{{ accountInitial }}</span>
        <span
          :class="[
            'absolute -bottom-0.5 -right-0.5 w-2.5 h-2.5 rounded-full ring-2 ring-[#F7F6FA] dark:ring-[#12101B]',
            player.authStatus.is_authenticated
              ? 'bg-[#22C55E]'
              : 'bg-[#9B94B2] dark:bg-[#6E6885]',
          ]"
        ></span>
      </button>
    </div>
  </header>
</template>
