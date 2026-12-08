/** A wall time can represent no instant during a DST gap, or two during an overlap. */
export function studyScheduleInstants(wallTime: string): number[] {
  const local = new Date(wallTime)
  if (!Number.isFinite(local.getTime())) return []
  const [year, month, day, hour, minute, second = 0] = wallTime.split(/[-T:]/).map(Number)
  const matches = (date: Date) => date.getFullYear() === year && date.getMonth() + 1 === month &&
    date.getDate() === day && date.getHours() === hour && date.getMinutes() === minute && date.getSeconds() === second
  if (!matches(local)) return []
  const offsets = new Set([-1, 0, 1].map(day => new Date(local.getTime() + day * 86_400_000).getTimezoneOffset()))
  return [...offsets].map(offset => new Date(local.getTime() + (offset - local.getTimezoneOffset()) * 60_000))
    .filter(matches).map(date => Math.floor(date.getTime() / 1000)).sort((first, second) => first - second)
}
