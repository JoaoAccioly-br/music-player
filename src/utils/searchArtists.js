const GENERIC_ARTIST_LABELS = new Set([
  'youtube music',
  'youtube music radio',
  'unknown artist',
  'artista desconhecido',
  'radio automatica',
  'autoplay radio',
  'song',
  'songs',
  'video',
  'videos',
  'musica',
  'musicas',
  'artist',
  'artista',
  'album',
  'single',
  'ep',
  'playlist',
  'podcast',
  'episode',
  'episodio',
  'station',
  'estacao',
  'radio',
  'explicit',
  'explicito',
  'live',
  'ao vivo',
  'profile',
  'perfil',
  'audiobook',
  'community playlist',
  'playlist da comunidade',
])

const DURATION_RE = /^\d{1,2}:\d{2}(?::\d{2})?$/

const ABBREVIATED_COUNT_RE =
  /^\d+(?:[.,]\d+)?\s*(?:k|m|b|t|mil|mi|bi|tri|thousand|million|billion|milhao|milhoes|bilhao|bilhoes)\.?$/i

const METRIC_KEYWORDS_RE =
  /\b(?:plays?|played|views?|viewed|listeners?|monthly\s+listeners?|subscribers?|reproduc(?:ao|oes)|reproduzid[ao]s?|tocad[ao]s?|visualizac(?:ao|oes)|ouvintes?|inscritos?|vezes|times|songs?|musicas?|tracks?|faixas?|videos?|episodes?|episodios?)\b/

function normalizeForMatch(value) {
  return value
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .replace(/\s+/g, ' ')
    .trim()
    .toLowerCase()
}

export function isValidArtistName(rawName) {
  if (typeof rawName !== 'string') return false
  const clean = rawName.trim()
  if (!clean) return false

  if (DURATION_RE.test(clean)) return false

  const normalized = normalizeForMatch(clean)
  if (!normalized) return false

  if (GENERIC_ARTIST_LABELS.has(normalized)) return false

  if (/^\d{4}$/.test(normalized)) {
    const year = Number(normalized)
    if (year >= 1900 && year <= 2100) return false
  }

  if (ABBREVIATED_COUNT_RE.test(normalized)) return false

  if (/\d/.test(normalized) && METRIC_KEYWORDS_RE.test(normalized)) return false

  return true
}

export function extractSearchArtists(tracks, maxCount = 5) {
  if (!Array.isArray(tracks) || maxCount <= 0) return []

  const indexByKey = new Map()
  const artists = []

  for (const item of tracks) {
    if (!item || typeof item !== 'object') continue
    const clean = typeof item.artist === 'string' ? item.artist.trim() : ''
    if (!isValidArtistName(clean)) continue

    const key = clean.toLowerCase()
    const thumb = typeof item.thumbnail_url === 'string' ? item.thumbnail_url.trim() : ''

    if (indexByKey.has(key)) {
      const existing = artists[indexByKey.get(key)]
      if (!existing.thumbnail_url && thumb) {
        existing.thumbnail_url = thumb
      }
      continue
    }

    if (artists.length >= maxCount) continue

    indexByKey.set(key, artists.length)
    artists.push({
      name: clean,
      thumbnail_url: thumb,
    })
  }

  return artists
}
