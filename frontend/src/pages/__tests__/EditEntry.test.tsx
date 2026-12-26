import { render, screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { MemoryRouter, Route, Routes } from 'react-router-dom'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { LogStoolPage } from '../LogStoolPage'
import { LogMealPage } from '../LogMealPage'
import { stoolApi, mealApi, ingredientApi } from '../../api/endpoints'

vi.mock('../../api/endpoints', () => ({
  stoolApi: { scale: vi.fn(), get: vi.fn(), create: vi.fn(), update: vi.fn(), remove: vi.fn() },
  mealApi: { get: vi.fn(), create: vi.fn(), update: vi.fn(), remove: vi.fn() },
  ingredientApi: { autocomplete: vi.fn(), create: vi.fn() },
}))

const scale = vi.mocked(stoolApi.scale)
const stoolGet = vi.mocked(stoolApi.get)
const stoolUpdate = vi.mocked(stoolApi.update)
const stoolRemove = vi.mocked(stoolApi.remove)
const mealGet = vi.mocked(mealApi.get)
const mealUpdate = vi.mocked(mealApi.update)

function renderAt(path: string, routes: React.ReactNode) {
  const queryClient = new QueryClient({ defaultOptions: { queries: { retry: false } } })
  return render(
    <QueryClientProvider client={queryClient}>
      <MemoryRouter initialEntries={[path]}>
        <Routes>
          {routes}
          <Route path="/timeline" element={<p>Your diary</p>} />
        </Routes>
      </MemoryRouter>
    </QueryClientProvider>,
  )
}

describe('editing a logged entry', () => {
  beforeEach(() => {
    vi.mocked(ingredientApi.autocomplete).mockResolvedValue([])
    scale.mockResolvedValue([
      { type: 4, label: 'Smooth and soft', description: 'Like a sausage.', band: 'NORMAL' },
      { type: 6, label: 'Mushy, ragged edges', description: 'Fluffy pieces.', band: 'LOOSE' },
    ])
    stoolGet.mockReset()
    stoolUpdate.mockReset()
    stoolRemove.mockReset()
    mealGet.mockReset()
    mealUpdate.mockReset()
  })

  it('loads an existing stool entry into the form and saves a correction', async () => {
    const user = userEvent.setup()
    stoolGet.mockResolvedValue({
      id: 's-1',
      occurredAt: '2026-04-01T08:00:00.000Z',
      bristolTypes: [{ type: 4, label: 'Smooth and soft', description: '', band: 'NORMAL' }],
      urgency: null,
      hadBlood: false,
      notes: null,
    })
    stoolUpdate.mockResolvedValue({
      id: 's-1',
      occurredAt: '2026-04-01T08:00:00.000Z',
      bristolTypes: [{ type: 6, label: 'Mushy, ragged edges', description: '', band: 'LOOSE' }],
      urgency: null,
      hadBlood: true,
      notes: null,
    })

    renderAt('/stool/s-1/edit', <Route path="/stool/:id/edit" element={<LogStoolPage />} />)

    // The stored type comes back selected, not a blank form.
    await waitFor(() =>
      expect(screen.getByRole('button', { name: /Type 4/ })).toHaveAttribute(
        'aria-pressed',
        'true',
      ),
    )

    // Swap it for another type.
    await user.click(screen.getByRole('button', { name: /Type 4/ }))
    await user.click(screen.getByRole('button', { name: /Type 6/ }))
    await user.click(screen.getByLabelText(/Blood was present/i))
    await user.click(screen.getByRole('button', { name: 'Save changes' }))

    await waitFor(() => expect(stoolUpdate).toHaveBeenCalledTimes(1))
    const [id, payload] = stoolUpdate.mock.calls[0]!
    expect(id).toBe('s-1')
    expect(payload.bristolTypes).toEqual([6])
    expect(payload.hadBlood).toBe(true)
  })

  it('records two types, and a third choice replaces the earlier one', async () => {
    const user = userEvent.setup()
    scale.mockResolvedValue(
      [3, 4, 6].map((type) => ({ type, label: '', description: '', band: 'NORMAL' })),
    )
    vi.mocked(stoolApi.create).mockResolvedValue({} as never)
    renderAt('/stool/new', <Route path="/stool/new" element={<LogStoolPage />} />)

    const button = (type: number) => screen.getByRole('button', { name: new RegExp(`Type ${type}`) })
    await screen.findByRole('button', { name: /Type 4/ })
    await user.click(button(4))
    await user.click(button(3))
    expect(button(4)).toHaveAttribute('aria-pressed', 'true')
    expect(button(3)).toHaveAttribute('aria-pressed', 'true')

    await user.click(button(6))
    expect(button(4)).toHaveAttribute('aria-pressed', 'false')
    await user.click(screen.getByRole('button', { name: 'Save entry' }))

    await waitFor(() => expect(stoolApi.create).toHaveBeenCalledTimes(1))
    expect(vi.mocked(stoolApi.create).mock.calls[0]![0].bristolTypes).toEqual([3, 6])
  })

  it('shows a stored time that is in the future instead of blanking the field', async () => {
    const future = new Date(Date.now() + 11 * 3600_000).toISOString()
    stoolGet.mockResolvedValue({
      id: 's-future',
      occurredAt: future,
      bristolTypes: [{ type: 4, label: 'Smooth and soft', description: '', band: 'NORMAL' }],
      urgency: null,
      hadBlood: false,
      notes: null,
    })

    renderAt('/stool/s-future/edit', <Route path="/stool/:id/edit" element={<LogStoolPage />} />)

    const input = (await screen.findByLabelText('When')) as HTMLInputElement
    expect(input.value).not.toBe('')
    // max must not exclude the value already in the field: iOS refuses to display an
    // out-of-range value, which would blank the very entry the user came to correct.
    expect(input.max >= input.value).toBe(true)
    // ...while still warning about it.
    expect(screen.getByText(/in the future/)).toBeInTheDocument()
  })

  it('returns to the view it was opened from, keeping that filter', async () => {
    const user = userEvent.setup()
    stoolGet.mockResolvedValue({
      id: 's-back',
      occurredAt: '2026-04-01T08:00:00.000Z',
      bristolTypes: [{ type: 4, label: 'Smooth and soft', description: '', band: 'NORMAL' }],
      urgency: null,
      hadBlood: false,
      notes: null,
    })

    const queryClient = new QueryClient({ defaultOptions: { queries: { retry: false } } })
    render(
      <QueryClientProvider client={queryClient}>
        <MemoryRouter
          initialEntries={[
            { pathname: '/stool/s-back/edit', state: { from: '/timeline?range=30' } },
          ]}
        >
          <Routes>
            <Route path="/stool/:id/edit" element={<LogStoolPage />} />
            <Route path="/timeline" element={<p>Your diary</p>} />
          </Routes>
        </MemoryRouter>
      </QueryClientProvider>,
    )

    await user.click(await screen.findByRole('button', { name: 'Cancel' }))
    expect(await screen.findByText('Your diary')).toBeInTheDocument()
  })

  it('asks before deleting an entry, then deletes it', async () => {
    const user = userEvent.setup()
    stoolGet.mockResolvedValue({
      id: 's-2',
      occurredAt: '2026-04-01T08:00:00.000Z',
      bristolTypes: [{ type: 4, label: 'Smooth and soft', description: '', band: 'NORMAL' }],
      urgency: null,
      hadBlood: false,
      notes: null,
    })
    stoolRemove.mockResolvedValue(undefined)

    renderAt('/stool/s-2/edit', <Route path="/stool/:id/edit" element={<LogStoolPage />} />)
    await screen.findByRole('button', { name: 'Save changes' })

    await user.click(screen.getByRole('button', { name: 'Delete' }))
    // Nothing happens until the second, explicit confirmation.
    expect(stoolRemove).not.toHaveBeenCalled()

    await user.click(screen.getByRole('button', { name: 'Yes, delete' }))
    await waitFor(() => expect(stoolRemove).toHaveBeenCalledWith('s-2'))

    // Regression: the page used to await a cache invalidation that refetched the
    // just-deleted entry, so it hung on "Deleting..." and never left the form.
    expect(await screen.findByText('Your diary')).toBeInTheDocument()
    expect(screen.queryByText('Deleting…')).not.toBeInTheDocument()
  })

  it('backing out of a delete leaves the entry alone', async () => {
    const user = userEvent.setup()
    stoolGet.mockResolvedValue({
      id: 's-3',
      occurredAt: '2026-04-01T08:00:00.000Z',
      bristolTypes: [{ type: 4, label: 'Smooth and soft', description: '', band: 'NORMAL' }],
      urgency: null,
      hadBlood: false,
      notes: null,
    })

    renderAt('/stool/s-3/edit', <Route path="/stool/:id/edit" element={<LogStoolPage />} />)
    await screen.findByRole('button', { name: 'Save changes' })

    await user.click(screen.getByRole('button', { name: 'Delete' }))
    await user.click(screen.getByRole('button', { name: 'Keep' }))

    expect(stoolRemove).not.toHaveBeenCalled()
    expect(screen.getByRole('button', { name: 'Delete' })).toBeInTheDocument()
  })

  it('loads a meal with its ingredients so one can be removed', async () => {
    const user = userEvent.setup()
    mealGet.mockResolvedValue({
      id: 'm-1',
      mealType: 'LUNCH',
      eatenAt: '2026-04-01T12:00:00.000Z',
      notes: null,
      ingredients: [
        {
          ingredient: { id: 'i-1', name: 'Rice', normalizedName: 'rice' },
          quantityNote: null,
        },
        {
          ingredient: { id: 'i-2', name: 'Anchovy', normalizedName: 'anchovy' },
          quantityNote: null,
        },
      ],
    })
    mealUpdate.mockResolvedValue({
      id: 'm-1',
      mealType: 'LUNCH',
      eatenAt: '2026-04-01T12:00:00.000Z',
      notes: null,
      ingredients: [],
    })

    renderAt('/meals/m-1/edit', <Route path="/meals/:id/edit" element={<LogMealPage />} />)

    // Both ingredients arrive as chips.
    expect(await screen.findByRole('button', { name: 'Remove Rice' })).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Remove Anchovy' })).toBeInTheDocument()

    await user.click(screen.getByRole('button', { name: 'Remove Anchovy' }))
    await user.click(screen.getByRole('button', { name: 'Save changes' }))

    await waitFor(() => expect(mealUpdate).toHaveBeenCalledTimes(1))
    const [id, payload] = mealUpdate.mock.calls[0]!
    expect(id).toBe('m-1')
    expect(payload.ingredients.map((i) => i.name)).toEqual(['Rice'])
  })

  it('a meal edited down to no ingredients is refused before hitting the API', async () => {
    const user = userEvent.setup()
    mealGet.mockResolvedValue({
      id: 'm-2',
      mealType: 'LUNCH',
      eatenAt: '2026-04-01T12:00:00.000Z',
      notes: null,
      ingredients: [
        { ingredient: { id: 'i-1', name: 'Rice', normalizedName: 'rice' }, quantityNote: null },
      ],
    })

    renderAt('/meals/m-2/edit', <Route path="/meals/:id/edit" element={<LogMealPage />} />)
    await user.click(await screen.findByRole('button', { name: 'Remove Rice' }))
    await user.click(screen.getByRole('button', { name: 'Save changes' }))

    expect(await screen.findByRole('alert')).toHaveTextContent('at least one ingredient')
    expect(mealUpdate).not.toHaveBeenCalled()
  })
})
