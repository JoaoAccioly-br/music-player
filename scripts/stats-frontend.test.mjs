import assert from 'node:assert/strict'
import fs from 'node:fs'
import path from 'node:path'
import { describe, it } from 'node:test'
import { fileURLToPath } from 'node:url'

import { formatDurationHuman } from '../src/utils/duration.js'

const __dirname = path.dirname(fileURLToPath(import.meta.url))
const repoRoot = path.resolve(__dirname, '..')

function readRepoFile(relPath) {
  return fs.readFileSync(path.join(repoRoot, relPath), 'utf8')
}

describe('formatDurationHuman (duration formatting regression tests)', () => {
  it('returns 0m for zero, negative, sub-second, NaN, and non-finite values', () => {
    assert.equal(formatDurationHuman(0), '0m')
    assert.equal(formatDurationHuman(-1), '0m')
    assert.equal(formatDurationHuman(-3600), '0m')
    assert.equal(formatDurationHuman(0.4), '0m')
    assert.equal(formatDurationHuman(Number.NaN), '0m')
    assert.equal(formatDurationHuman(Number.POSITIVE_INFINITY), '0m')
    assert.equal(formatDurationHuman(Number.NEGATIVE_INFINITY), '0m')
  })

  it('formats durations under 1 minute in seconds', () => {
    assert.equal(formatDurationHuman(1), '1s')
    assert.equal(formatDurationHuman(30), '30s')
    assert.equal(formatDurationHuman(59), '59s')
    assert.equal(formatDurationHuman(59.9), '59s')
  })

  it('preserves remaining seconds for durations between 1 minute and 1 hour', () => {
    assert.equal(formatDurationHuman(60), '1m')
    assert.equal(formatDurationHuman(90), '1m 30s')
    assert.equal(formatDurationHuman(90.8), '1m 30s')
    assert.equal(formatDurationHuman(204), '3m 24s')
    assert.equal(formatDurationHuman(215), '3m 35s')
    assert.equal(formatDurationHuman(600), '10m')
    assert.equal(formatDurationHuman(3599), '59m 59s')
  })

  it('formats durations of 1 hour or longer as hours and optional minutes', () => {
    assert.equal(formatDurationHuman(3600), '1h')
    assert.equal(formatDurationHuman(3659), '1h')
    assert.equal(formatDurationHuman(3660), '1h 1m')
    assert.equal(formatDurationHuman(3665), '1h 1m')
    assert.equal(formatDurationHuman(7320), '2h 2m')
  })
})

describe('i18n.ts (re-export & bilingual stats modal/toast keys)', () => {
  const i18nSrc = readRepoFile('src/i18n.ts')

  it('re-exports formatDurationHuman from the pure duration utility', () => {
    assert.match(i18nSrc, /from '\.\/utils\/duration'/)
    assert.match(i18nSrc, /export \{ formatDurationHuman \}/)
  })

  it('defines EN and PT translations for stats refresh toast and clear confirmation modal', () => {
    const requiredKeys = [
      'toast.statsRefreshed',
      'stats.clearModalTitle',
      'stats.clearModalDescription',
      'stats.clearing',
    ]

    for (const key of requiredKeys) {
      const matches = i18nSrc.match(new RegExp(`'${key.replace('.', '\\.')}':`, 'g')) ?? []
      assert.equal(
        matches.length,
        2,
        `Expected '${key}' to be defined in both EN and PT dictionaries (found ${matches.length})`
      )
    }
  })
})

describe('player.ts (stats request-ID race guard & clear history concurrency)', () => {
  const playerSrc = readRepoFile('src/stores/player.ts')

  it('tracks and exports isClearingStats', () => {
    assert.match(playerSrc, /const isClearingStats = ref\(false\)/)
    assert.match(playerSrc, /return \{[\s\S]*\bisClearingStats,[\s\S]*\}/)
  })

  it('guards loadListeningStats against stale responses and returns Promise<boolean>', () => {
    const loadFnMatch = playerSrc.match(
      /let latestStatsRequestId = 0\s+async function loadListeningStats\([^)]*\): Promise<boolean> \{[\s\S]*?\n  \}/
    )
    assert.ok(loadFnMatch, 'Expected latestStatsRequestId + loadListeningStats(...): Promise<boolean>')
    const loadFn = loadFnMatch[0]

    assert.match(loadFn, /const requestId = \+\+latestStatsRequestId/)
    assert.match(loadFn, /if \(requestId !== latestStatsRequestId\) return false/)
    assert.match(loadFn, /if \(requestId === latestStatsRequestId\) \{\s*isLoadingStats\.value = false\s*\}/)
    assert.match(loadFn, /return true/)
  })

  it('guards clearListeningHistory against concurrent calls and invalidates in-flight stats/recent requests before and after invoke', () => {
    const clearFnMatch = playerSrc.match(
      /async function clearListeningHistory\(\): Promise<boolean> \{[\s\S]*?\n  \}/
    )
    assert.ok(clearFnMatch, 'Expected clearListeningHistory(): Promise<boolean>')
    const clearFn = clearFnMatch[0]

    assert.match(clearFn, /if \(isClearingStats\.value\) return false/)
    assert.match(clearFn, /isClearingStats\.value = true/)

    const invokeIdx = clearFn.indexOf("await invoke('clear_listening_history')")
    assert.ok(invokeIdx > 0, 'Expected invoke clear_listening_history')

    const beforeInvoke = clearFn.slice(0, invokeIdx)
    const afterInvoke = clearFn.slice(invokeIdx)

    assert.match(beforeInvoke, /latestStatsRequestId \+= 1/)
    assert.match(beforeInvoke, /latestRecentRequestId \+= 1/)
    assert.match(afterInvoke, /latestStatsRequestId \+= 1/)
    assert.match(afterInvoke, /latestRecentRequestId \+= 1/)
    assert.match(afterInvoke, /finally \{\s*isClearingStats\.value = false\s*\}/)
  })
})

describe('StatsView.vue (toolbar alignment, reload feedback, relative clock, and clear modal)', () => {
  const statsViewSrc = readRepoFile('src/components/StatsView.vue')

  it('orders period options chronologically: today -> week -> month -> all', () => {
    const periodBlock = statsViewSrc.match(/const periodOptions[\s\S]*?\]/)?.[0] ?? ''
    const ids = [...periodBlock.matchAll(/id:\s*'(\w+)'/g)].map((m) => m[1])
    assert.deepEqual(ids, ['today', 'week', 'month', 'all'])
  })

  it('aligns header and all three toolbar controls with identical h-10 rounded-2xl shrink-0 geometry', () => {
    assert.match(statsViewSrc, /flex flex-col gap-4 lg:flex-row lg:items-center lg:justify-between/)
    assert.match(statsViewSrc, /min-w-0 flex-1 space-y-1/)
    assert.match(statsViewSrc, /max-w-lg/)
    assert.match(statsViewSrc, /flex flex-wrap sm:flex-nowrap items-center gap-2 shrink-0/)

    // Period switcher, refresh button, and clear history button all use h-10 rounded-2xl shrink-0
    assert.match(statsViewSrc, /inline-flex items-center h-10 gap-1 p-1 rounded-2xl shrink-0/)
    assert.match(statsViewSrc, /inline-flex items-center justify-center w-10 h-10 rounded-2xl shrink-0/)
    assert.match(
      statsViewSrc,
      /inline-flex items-center justify-center gap-1\.5 h-10 px-3\.5 rounded-2xl text-xs font-semibold whitespace-nowrap shrink-0 border/
    )
  })

  it('gives visible reload feedback via isRefreshing, 380ms spin floor, reactive nowUnixSecs, and toast', () => {
    assert.match(statsViewSrc, /const isRefreshing = ref\(false\)/)
    assert.match(statsViewSrc, /const nowUnixSecs = ref\(Math\.floor\(Date\.now\(\) \/ 1000\)\)/)
    assert.match(statsViewSrc, /setTimeout\([\s\S]*?380\)/)
    assert.match(statsViewSrc, /player\.showToast\(t\('toast\.statsRefreshed'\), 'info'\)/)
    assert.match(statsViewSrc, /:aria-label="t\('stats\.refresh'\)"/)
    assert.match(statsViewSrc, /isRefreshing \|\| player\.isLoadingStats \? 'animate-spin' : ''/)

    // formatRelativeTime uses reactive nowUnixSecs instead of direct Date.now()
    const relFn = statsViewSrc.match(/function formatRelativeTime[\s\S]*?\n\}/)?.[0] ?? ''
    assert.match(relFn, /nowUnixSecs\.value/)
    assert.doesNotMatch(relFn, /Date\.now\(\)/)
  })

  it('replaces 2-click inline clear swap with a Teleport confirmation modal and canClearHistory visibility', () => {
    assert.doesNotMatch(statsViewSrc, /confirmingClear/)
    assert.match(
      statsViewSrc,
      /const canClearHistory = computed\(\(\) => hasPlays\.value \|\| player\.recentTracks\.length > 0\)/
    )
    assert.match(statsViewSrc, /v-if="canClearHistory"/)
    assert.match(statsViewSrc, /<Teleport to="body">/)
    assert.match(statsViewSrc, /role="dialog"/)
    assert.match(statsViewSrc, /aria-modal="true"/)
    assert.match(statsViewSrc, /@click\.self="closeClearModal"/)
    assert.match(statsViewSrc, /t\('stats\.clearModalTitle'\)/)
    assert.match(statsViewSrc, /t\('stats\.clearModalDescription'\)/)
    assert.match(statsViewSrc, /t\('stats\.clearing'\)/)
    assert.match(statsViewSrc, /window\.addEventListener\('keydown', handleKeyDown\)/)
    assert.match(statsViewSrc, /window\.removeEventListener\('keydown', handleKeyDown\)/)
  })

  it('uses min-w-[3.75rem] whitespace-nowrap on Top Tracks duration column so mm ss values never wrap or clip', () => {
    assert.match(statsViewSrc, /min-w-\[3\.75rem\] whitespace-nowrap text-right/)
    assert.doesNotMatch(statsViewSrc, /tabular-nums w-12 text-right/)
  })
})
