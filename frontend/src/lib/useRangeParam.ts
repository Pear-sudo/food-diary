import { useCallback } from 'react'
import { useSearchParams } from 'react-router-dom'
import { rangeOptions } from '../components/RangePicker'

/** Accepts only a value the picker can show, so nothing can leave it with none selected. */
function parseDays(raw: string | null): number | undefined {
  return rangeOptions.find((option) => String(option.days) === raw)?.days
}

// Storage can be unavailable, in some private windows for example. Forgetting the choice
// is fine then; failing to show the page is not.
function recall(key: string): string | null {
  try {
    return localStorage.getItem(key)
  } catch {
    return null
  }
}

function remember(key: string, days: number): void {
  try {
    localStorage.setItem(key, String(days))
  } catch {
    // Nothing to do: the URL still holds it for this visit.
  }
}

/**
 * The date range a page shows. The URL wins, so a refresh, back/forward and links all
 * work. Without one there, as when arriving from the menu, it is the last range chosen on
 * this device for this page, and only then the fallback.
 */
export function useRangeParam(
  page: string,
  fallbackDays: number,
): [number, (days: number) => void] {
  const [searchParams, setSearchParams] = useSearchParams()
  const key = `range:${page}`

  const days = parseDays(searchParams.get('range')) ?? parseDays(recall(key)) ?? fallbackDays

  const setDays = useCallback(
    (next: number) => {
      remember(key, next)
      setSearchParams(
        (previous) => {
          const updated = new URLSearchParams(previous)
          updated.set('range', String(next))
          return updated
        },
        // replace: changing a filter is not a navigation worth a history entry.
        { replace: true },
      )
    },
    [key, setSearchParams],
  )

  return [days, setDays]
}
