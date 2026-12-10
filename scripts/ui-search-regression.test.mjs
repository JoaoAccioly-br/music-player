import assert from 'node:assert/strict'
import fs from 'node:fs'
import path from 'node:path'
import { describe, it } from 'node:test'
import { fileURLToPath } from 'node:url'

import { extractSearchArtists, isValidArtistName } from '../src/utils/searchArtists.js'

const __dirname = path.dirname(fileURLToPath(import.meta.url))
const repoRoot = path.resolve(__dirname, '..')

function readRepoFile(relPath) {
  return fs.readFileSync(path.join(repoRoot, relPath), 'utf8')
}

describe('Sleep Timer UI & Tailwind v3 opacity regression tests', () => {
  const sleepPopoverSrc = readRepoFile('src/components/SleepTimerPopover.vue')
  const playerBarSrc = readRepoFile('src/components/PlayerBar.vue')
  const queueDrawerSrc = readRepoFile('src/components/QueueDrawer.vue')
  const appSrc = readRepoFile('src/App.vue')

  it('contains zero invalid Tailwind v3 opacity modifiers (/98, /12) across sleep timer and player views', () => {
    const invalidModifierRe = /(?:bg|border|text|ring|from|via|to|fill|stroke)-[^\s'"`]+\/(?:98|12)(?=[\s'"`]|$)/g
    const files = [
      ['src/components/SleepTimerPopover.vue', sleepPopoverSrc],
      ['src/components/PlayerBar.vue', playerBarSrc],
      ['src/components/QueueDrawer.vue', queueDrawerSrc],
      ['src/App.vue', appSrc],
    ]

    for (const [filePath, src] of files) {
      const matches = src.match(invalidModifierRe) ?? []
      assert.deepEqual(
        matches,
        [],
        `Expected zero invalid Tailwind v3 /98 or /12 opacity modifiers in ${filePath}, found: ${matches.join(', ')}`
      )
    }

    assert.match(playerBarSrc, /rounded-full bg-white\/15 overflow-hidden/)
    assert.match(queueDrawerSrc, /dark:bg-\[#22C55E\]\/15/)
  })

  it('implements SleepTimerPopover with Teleport, accessible menu roles, solid opaque surfaces, and zero backdrop-blur', () => {
    assert.match(sleepPopoverSrc, /<Teleport to="body">/)
    assert.match(sleepPopoverSrc, /fixed z-\[95\]/)
    assert.match(sleepPopoverSrc, /role="menu"/)
    assert.match(sleepPopoverSrc, /role="menuitem"/)
    assert.match(sleepPopoverSrc, /bg-\[#1B172B\] border border-white\/15/)
    assert.match(
      sleepPopoverSrc,
      /bg-white dark:bg-\[#1B172B\] border border-\[rgba\(120,100,180,0\.2\)\] dark:border-white\/15/
    )
    assert.doesNotMatch(sleepPopoverSrc, /backdrop-blur/)
  })

  it('clamps SleepTimerPopover coordinates to viewport bounds and dismisses on outside pointerdown, Escape, resize, and blur', () => {
    assert.match(sleepPopoverSrc, /anchorEl\.getBoundingClientRect\(\)/)
    assert.match(sleepPopoverSrc, /window\.innerWidth/)
    assert.match(sleepPopoverSrc, /window\.innerHeight/)
    assert.match(sleepPopoverSrc, /Math\.min\(Math\.max\(margin,\s*rawLeft\),\s*maxX\)/)
    assert.match(sleepPopoverSrc, /Math\.min\(Math\.max\(margin,\s*rawTop\),\s*maxY\)/)

    // Outside click ignores clicks inside both menuRef and anchorEl
    assert.match(sleepPopoverSrc, /menuRef\.value\.contains\(target\)/)
    assert.match(sleepPopoverSrc, /props\.anchorEl\.contains\(target\)/)
    assert.match(sleepPopoverSrc, /addEventListener\('pointerdown',/)
    assert.match(sleepPopoverSrc, /addEventListener\('keydown',/)
    assert.match(sleepPopoverSrc, /event\.key === 'Escape'/)
    assert.match(sleepPopoverSrc, /addEventListener\('resize',/)
    assert.match(sleepPopoverSrc, /addEventListener\('blur',/)
  })

  it('wires SleepTimerPopover into PlayerBar.vue and both fullscreen triggers in App.vue with no inline blurred sleep popovers', () => {
    assert.match(playerBarSrc, /import SleepTimerPopover from '\.\/SleepTimerPopover\.vue'/)
    assert.match(
      playerBarSrc,
      /<SleepTimerPopover[\s\S]*?:open="sleepMenuOpen"[\s\S]*?:anchor-el="sleepTriggerRef"[\s\S]*?placement="top"[\s\S]*?align="right"[\s\S]*?surface="dark"/
    )
    assert.doesNotMatch(playerBarSrc, /bg-\[#1B172B\]\/98/)

    assert.match(appSrc, /import SleepTimerPopover from '\.\/components\/SleepTimerPopover\.vue'/)
    const popoverUsages = appSrc.match(/<SleepTimerPopover\b/g) ?? []
    assert.equal(popoverUsages.length, 2, 'Expected exactly 2 SleepTimerPopover instances in App.vue')
    assert.match(
      appSrc,
      /<SleepTimerPopover[\s\S]*?:open="fullscreenSleepAnchor === 'top'"[\s\S]*?:anchor-el="fullscreenTopSleepRef"[\s\S]*?placement="bottom"[\s\S]*?align="right"[\s\S]*?surface="adaptive"/
    )
    assert.match(
      appSrc,
      /<SleepTimerPopover[\s\S]*?:open="fullscreenSleepAnchor === 'bottom'"[\s\S]*?:anchor-el="fullscreenBottomSleepRef"[\s\S]*?placement="top"[\s\S]*?align="center"[\s\S]*?surface="adaptive"/
    )
    assert.doesNotMatch(appSrc, /handleDocumentPointerDown/)
  })
})

describe('isValidArtistName & extractSearchArtists (Search Artists regression tests)', () => {
  it('rejects Portuguese and English play counts, listener/subscriber counts, durations, years, and generic labels', () => {
    const invalidNames = [
      '125 mi de reproduções',
      'Reproduzida 125 mi de vezes',
      'Tocada 125 mi de vezes',
      'Played 125M times',
      '125M plays',
      '450M views',
      '125 mi de visualizações',
      '115 mi de ouvintes mensais',
      '115M monthly listeners',
      '12 mi de inscritos',
      '12M subscribers',
      '25 songs',
      '12 músicas',
      '125M',
      '1,2 mi',
      '450 mil',
      '2.5B',
      '99K',
      '2024',
      '1998',
      'YouTube Music',
      'YouTube Music Radio',
      'Unknown Artist',
      'Artista desconhecido',
      'Rádio Automática',
      'Autoplay Radio',
      'Artista',
      'Artist',
      'Música',
      'Song',
      'Songs',
      'Video',
      'Álbum',
      'Playlist',
      'Explicit',
      'Ao vivo',
      '3:45',
      '1:02:03',
      '',
      '   ',
      null,
      undefined,
    ]

    for (const candidate of invalidNames) {
      assert.equal(
        isValidArtistName(candidate),
        false,
        `Expected isValidArtistName(${JSON.stringify(candidate)}) to be false`
      )
    }
  })

  it('accepts real artist names including numeric and keyword-adjacent edge cases', () => {
    const validNames = [
      'The Weeknd',
      'Coldplay',
      'Playboi Carti',
      'Radiohead',
      '21 Savage',
      '50 Cent',
      '30 Seconds to Mars',
      'Blink-182',
      '100 gecs',
      'Tyler, The Creator',
      'Maroon 5',
      'Sum 41',
      'Daft Punk',
      'Legião Urbana',
    ]

    for (const artist of validNames) {
      assert.equal(
        isValidArtistName(artist),
        true,
        `Expected isValidArtistName(${JSON.stringify(artist)}) to be true`
      )
    }
  })

  it('strips invalid artists, deduplicates case-insensitively, backfills missing thumbnails, and caps at maxCount', () => {
    const tracks = [
      { artist: '125 mi de reproduções', thumbnail_url: 'https://img/bad1.jpg' },
      { artist: 'Played 125M times', thumbnail_url: 'https://img/bad2.jpg' },
      { artist: 'The Weeknd', thumbnail_url: '' },
      { artist: 'the weeknd', thumbnail_url: 'https://img/weeknd.jpg' },
      { artist: 'Coldplay', thumbnail_url: 'https://img/coldplay.jpg' },
      { artist: 'YouTube Music', thumbnail_url: 'https://img/ytm.jpg' },
      { artist: 'Playboi Carti', thumbnail_url: 'https://img/carti.jpg' },
      { artist: '21 Savage', thumbnail_url: 'https://img/savage.jpg' },
      { artist: 'Radiohead', thumbnail_url: '' },
      { artist: 'Daft Punk', thumbnail_url: 'https://img/daft.jpg' },
      { artist: 'radiohead', thumbnail_url: 'https://img/radiohead.jpg' },
    ]

    const result = extractSearchArtists(tracks, 5)
    assert.deepEqual(result, [
      { name: 'The Weeknd', thumbnail_url: 'https://img/weeknd.jpg' },
      { name: 'Coldplay', thumbnail_url: 'https://img/coldplay.jpg' },
      { name: 'Playboi Carti', thumbnail_url: 'https://img/carti.jpg' },
      { name: '21 Savage', thumbnail_url: 'https://img/savage.jpg' },
      { name: 'Radiohead', thumbnail_url: 'https://img/radiohead.jpg' },
    ])

    const capped = extractSearchArtists(tracks, 2)
    assert.equal(capped.length, 2)
    assert.equal(capped[0].name, 'The Weeknd')
    assert.equal(capped[1].name, 'Coldplay')
  })

  it('wires extractSearchArtists, isValidArtistName, and filter reset to all into App.vue and TrackContextMenu.vue', () => {
    const appSrc = readRepoFile('src/App.vue')
    const ctxMenuSrc = readRepoFile('src/components/TrackContextMenu.vue')

    assert.match(appSrc, /import \{ extractSearchArtists, isValidArtistName \} from '\.\/utils\/searchArtists'/)
    assert.match(appSrc, /extractSearchArtists\(displayedSearchResults\.value,\s*5\)/)
    assert.match(appSrc, /if \(!isValidArtistName\(artistName\)\) continue/)
    assert.match(
      appSrc,
      /async function handleSearchArtistClick\(artistName: string\)[\s\S]*?if \(!isValidArtistName\(clean\)\) return[\s\S]*?await player\.searchMusic\(clean,\s*'all'\)/
    )
    assert.match(appSrc, /@click="handleSearchArtistClick\(artist\.name\)"/)

    assert.match(ctxMenuSrc, /import \{ isValidArtistName \} from '\.\.\/utils\/searchArtists'/)
    assert.match(ctxMenuSrc, /const canSearchArtist = computed\(\(\) => isValidArtistName\(track\.value\?\.artist\)\)/)
  })
})
