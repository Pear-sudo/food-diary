import { render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { MemoryRouter } from 'react-router-dom'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { TimelinePage } from '../TimelinePage'
import { diaryApi } from '../../api/endpoints'
import type { TimelineEvent } from '../../api/types'

vi.mock('../../api/endpoints', () => ({
  diaryApi: { timeline: vi.fn() },
}))

const timeline = vi.mocked(diaryApi.timeline)

function mealEvent(occurredAt: string, loggedAt: string, name: string): TimelineEvent {
  return {
    kind: 'MEAL',
    occurredAt,
    loggedAt,
    meal: {
      id: `m-${name}`,
      mealType: 'LUNCH',
      eatenAt: occurredAt,
      notes: null,
      ingredients: [
        { ingredient: { id: `i-${name}`, name, normalizedName: name.toLowerCase() }, quantityNote: null },
      ],
    },
  }
}

function renderPage(path = '/timeline') {
  const queryClient = new QueryClient({ defaultOptions: { queries: { retry: false } } })
  return render(
    <QueryClientProvider client={queryClient}>
      <MemoryRouter initialEntries={[path]}>
        <TimelinePage />
      </MemoryRouter>
    </QueryClientProvider>,
  )
}

describe('TimelinePage', () => {
  beforeEach(() => {
    timeline.mockReset()
    localStorage.clear()
  })

  it('groups by the day the entry happened, not the day it was logged', async () => {
    // All three were written down on the 10th, but describe different days.
    const loggedAt = '2026-05-10T20:00:00.000Z'
    timeline.mockResolvedValue([
      mealEvent('2026-05-10T12:00:00.000Z', loggedAt, 'Rice'),
      mealEvent('2026-05-09T12:00:00.000Z', loggedAt, 'Oats'),
      mealEvent('2026-05-08T12:00:00.000Z', loggedAt, 'Beans'),
    ])

    renderPage()
    await screen.findByText('Rice')

    // Three separate day groups, not one lump under the logging date.
    expect(screen.getAllByRole('heading', { level: 2 })).toHaveLength(3)

    // ...and they read newest-occurrence first down the page.
    const text = document.body.textContent ?? ''
    expect(text.indexOf('Rice')).toBeLessThan(text.indexOf('Oats'))
    expect(text.indexOf('Oats')).toBeLessThan(text.indexOf('Beans'))
  })

  it('marks entries that were written down well after the fact', async () => {
    timeline.mockResolvedValue([
      // Logged the same day: no marker, the timing was recorded as it happened.
      mealEvent('2026-05-10T12:00:00.000Z', '2026-05-10T13:00:00.000Z', 'Rice'),
      // Backfilled three days later.
      mealEvent('2026-05-07T12:00:00.000Z', '2026-05-10T13:00:00.000Z', 'Oats'),
    ])

    renderPage()
    await screen.findByText('Rice')

    expect(screen.getByText('+3d')).toBeInTheDocument()
    expect(screen.queryByText('+0d')).not.toBeInTheDocument()
  })

  it('restores the range from the URL instead of resetting on reload', async () => {
    timeline.mockResolvedValue([])
    // A reload lands here with the query string intact; the picker must follow it.
    renderPage('/timeline?range=30')

    expect(await screen.findByRole('button', { name: '30 days' })).toHaveAttribute(
      'aria-pressed',
      'true',
    )
    expect(screen.getByRole('button', { name: 'All' })).toHaveAttribute('aria-pressed', 'false')
  })

  it('ignores a range in the URL that the picker cannot show', async () => {
    timeline.mockResolvedValue([])
    renderPage('/timeline?range=12345')

    // Falls back to the default rather than leaving nothing selected.
    expect(await screen.findByRole('button', { name: '7 days' })).toHaveAttribute(
      'aria-pressed',
      'true',
    )
  })

  it('writes the chosen range into the URL so a refresh keeps it', async () => {
    const user = userEvent.setup()
    timeline.mockResolvedValue([])
    renderPage('/timeline')

    await user.click(await screen.findByRole('button', { name: '30 days' }))

    expect(screen.getByRole('button', { name: '30 days' })).toHaveAttribute('aria-pressed', 'true')
    expect(timeline).toHaveBeenLastCalledWith({ from: expect.any(String) })
  })

  it('shows the last 7 days until told otherwise', async () => {
    timeline.mockResolvedValue([])
    renderPage()

    expect(await screen.findByRole('button', { name: '7 days' })).toHaveAttribute(
      'aria-pressed',
      'true',
    )
    const from = new Date(timeline.mock.calls[0]![0]!.from!).getTime()
    expect(from).toBeGreaterThan(Date.now() - 8 * 86_400_000)
  })

  it('remembers the chosen range when coming back without it in the URL', async () => {
    const user = userEvent.setup()
    timeline.mockResolvedValue([])
    const { unmount } = renderPage()
    // "All" is stored as 0, which must not be mistaken for nothing chosen.
    await user.click(await screen.findByRole('button', { name: 'All' }))
    unmount()

    // The menu links to the plain address.
    renderPage('/timeline')
    expect(screen.getByRole('button', { name: 'All' })).toHaveAttribute('aria-pressed', 'true')
    expect(timeline).toHaveBeenLastCalledWith({ from: new Date(0).toISOString() })
  })

  it('ignores a remembered range that the picker cannot show', () => {
    timeline.mockResolvedValue([])
    localStorage.setItem('range:timeline', '12345')
    renderPage()
    expect(screen.getByRole('button', { name: '7 days' })).toHaveAttribute('aria-pressed', 'true')
  })
})
