/**
 * The API speaks ISO-8601 instants; <input type="datetime-local"> speaks wall-clock
 * time with no zone. These two functions are the only place that conversion happens.
 */

export function toLocalInputValue(date: Date): string {
  const pad = (n: number) => String(n).padStart(2, '0')
  return (
    `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}` +
    `T${pad(date.getHours())}:${pad(date.getMinutes())}`
  )
}

export function fromLocalInputValue(value: string): string {
  return new Date(value).toISOString()
}

export function nowLocalInputValue(): string {
  return toLocalInputValue(new Date())
}

const timeFormatter = new Intl.DateTimeFormat(undefined, { hour: '2-digit', minute: '2-digit' })
const dayFormatter = new Intl.DateTimeFormat(undefined, {
  weekday: 'long',
  day: 'numeric',
  month: 'long',
})

/** A diary outlives a calendar year, so older entries have to say which one. */
const dayWithYearFormatter = new Intl.DateTimeFormat(undefined, {
  weekday: 'long',
  day: 'numeric',
  month: 'long',
  year: 'numeric',
})

export function formatTime(iso: string): string {
  return timeFormatter.format(new Date(iso))
}

export function formatDay(iso: string): string {
  const date = new Date(iso)
  const today = new Date()
  const yesterday = new Date(today)
  yesterday.setDate(today.getDate() - 1)

  if (isSameDay(date, today)) return 'Today'
  if (isSameDay(date, yesterday)) return 'Yesterday'
  return date.getFullYear() === today.getFullYear()
    ? dayFormatter.format(date)
    : dayWithYearFormatter.format(date)
}

/** Stable key for grouping events into days in the viewer's own time zone. */
export function dayKey(iso: string): string {
  const date = new Date(iso)
  const pad = (n: number) => String(n).padStart(2, '0')
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}`
}

function isSameDay(a: Date, b: Date): boolean {
  return (
    a.getFullYear() === b.getFullYear() &&
    a.getMonth() === b.getMonth() &&
    a.getDate() === b.getDate()
  )
}

/**
 * Start of a filter range. `days === 0` means everything ever recorded -- without it,
 * an entry backfilled for a date outside the window silently disappears from the
 * user's own diary, which looks like the entry was lost.
 */
export function rangeStart(days: number): string {
  return days === 0 ? new Date(0).toISOString() : startOfDaysAgo(days)
}

/**
 * Upper bound for a date-time input that must never exclude what is already in it.
 *
 * New entries cap at now, but an entry already stored with a future time has to stay
 * editable -- and iOS refuses to display a value outside [min, max], so capping at now
 * would blank out the very field the user needs to correct.
 */
export function maxDateTimeFor(currentValue: string): string {
  const now = nowLocalInputValue()
  // Both are "YYYY-MM-DDTHH:mm", so lexicographic order is chronological order.
  return currentValue > now ? currentValue : now
}

/**
 * True when a datetime-local value is in the future. The native picker makes this
 * easy to do by accident: changing "12:08 PM" to "11:00" leaves the AM/PM wheel on
 * PM, so the entry lands twelve hours later and sorts to the top of the day.
 */
export function isFutureInputValue(value: string): boolean {
  const chosen = new Date(value).getTime()
  return Number.isFinite(chosen) && chosen > Date.now() + 60_000
}

/** How much later than the event itself it was written down. */
export function daysBetween(occurredAt: string, loggedAt: string): number {
  return Math.floor(
    (new Date(loggedAt).getTime() - new Date(occurredAt).getTime()) / 86_400_000,
  )
}

/** ISO instant for midnight local time, `daysAgo` days back. Used by range filters. */
export function startOfDaysAgo(daysAgo: number): string {
  const date = new Date()
  date.setDate(date.getDate() - daysAgo)
  date.setHours(0, 0, 0, 0)
  return date.toISOString()
}
