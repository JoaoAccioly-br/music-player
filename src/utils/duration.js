export function formatDurationHuman(seconds) {
  if (!Number.isFinite(seconds) || seconds <= 0) return '0m'
  const totalSecs = Math.floor(seconds)
  if (totalSecs <= 0) return '0m'
  const hours = Math.floor(totalSecs / 3600)
  const mins = Math.floor((totalSecs % 3600) / 60)
  const secs = totalSecs % 60

  if (hours > 0) {
    return mins > 0 ? `${hours}h ${mins}m` : `${hours}h`
  }
  if (mins > 0) {
    return secs > 0 ? `${mins}m ${secs}s` : `${mins}m`
  }
  return `${secs}s`
}
