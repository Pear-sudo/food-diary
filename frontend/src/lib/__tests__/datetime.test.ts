import { describe, expect, it } from 'vitest'
import { formatDay, maxDateTimeFor, nowLocalInputValue, rangeStart } from '../datetime'

describe('formatDay', () => {
  it('labels today and yesterday in words', () => {
    const today = new Date()
    const yesterday = new Date(today)
    yesterday.setDate(today.getDate() - 1)

    expect(formatDay(today.toISOString())).toBe('Today')
    expect(formatDay(yesterday.toISOString())).toBe('Yesterday')
  })

  it('omits the year within the current year but includes it for older entries', () => {
    const thisYear = new Date()
    thisYear.setMonth(0, 15)
    const earlier = new Date(thisYear)
    earlier.setFullYear(thisYear.getFullYear() - 2)

    // A diary outlives a calendar year, so "Thursday, 15 January" alone is ambiguous.
    expect(formatDay(thisYear.toISOString())).not.toContain(String(thisYear.getFullYear()))
    expect(formatDay(earlier.toISOString())).toContain(String(earlier.getFullYear()))
  })
})

describe('maxDateTimeFor', () => {
  it('caps at now for a value in the past', () => {
    expect(maxDateTimeFor('2020-01-01T09:00')).toBe(nowLocalInputValue())
  })

  it('never excludes a value that is already in the field', () => {
    // iOS refuses to render a value outside [min, max], which would blank out the
    // stored time on exactly the entry the user opened in order to correct it.
    const future = '2099-01-01T09:00'
    expect(maxDateTimeFor(future)).toBe(future)
  })
})

describe('rangeStart', () => {
  it('treats zero days as everything ever recorded', () => {
    expect(rangeStart(0)).toBe(new Date(0).toISOString())
  })

  it('counts back from today for a real window', () => {
    expect(new Date(rangeStart(7)).getTime()).toBeLessThan(Date.now())
    expect(new Date(rangeStart(7)).getTime()).toBeGreaterThan(Date.now() - 8 * 86_400_000)
  })
})
