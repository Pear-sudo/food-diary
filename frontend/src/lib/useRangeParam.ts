import { useCallback } from 'react'
import { useSearchParams } from 'react-router-dom'
import { rangeOptions } from '../components/RangePicker'

/**
 * Keeps the selected date range in the URL rather than in component state, so it
 * survives a refresh, works with back/forward, and can be linked to. Component state
 * was lost on every reload, which silently threw the user back to the default.
 */
export function useRangeParam(fallbackDays: number): [number, (days: number) => void] {
  const [searchParams, setSearchParams] = useSearchParams()

  const raw = searchParams.get('range')
  const parsed = raw === null ? Number.NaN : Number(raw)
  // Only accept a value the picker can actually show, so a hand-edited or stale URL
  // cannot leave the control with nothing selected.
  const days = rangeOptions.some((option) => option.days === parsed) ? parsed : fallbackDays

  const setDays = useCallback(
    (next: number) => {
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
    [setSearchParams],
  )

  return [days, setDays]
}
