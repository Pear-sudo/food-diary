import { render, screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { IngredientsPage } from '../IngredientsPage'
import { ApiError } from '../../api/client'
import { ingredientApi } from '../../api/endpoints'

vi.mock('../../api/endpoints', () => ({
  ingredientApi: { listAll: vi.fn(), create: vi.fn(), rename: vi.fn(), remove: vi.fn() },
}))

const listAll = vi.mocked(ingredientApi.listAll)
const create = vi.mocked(ingredientApi.create)
const rename = vi.mocked(ingredientApi.rename)
const remove = vi.mocked(ingredientApi.remove)

function renderPage() {
  const queryClient = new QueryClient({ defaultOptions: { queries: { retry: false } } })
  return render(
    <QueryClientProvider client={queryClient}>
      <IngredientsPage />
    </QueryClientProvider>,
  )
}

describe('IngredientsPage', () => {
  beforeEach(() => {
    listAll.mockReset()
    create.mockReset()
    rename.mockReset()
    remove.mockReset()
    listAll.mockResolvedValue([
      {
        id: 'i-1',
        name: 'Tomatoe',
        normalizedName: 'tomatoe',
        mealCount: 3,
        lastUsedAt: new Date().toISOString(),
      },
      { id: 'i-2', name: 'Tomato', normalizedName: 'tomato', mealCount: 5, lastUsedAt: null },
    ])
  })

  it('sorts by most used when asked, so the heavy hitters surface first', async () => {
    const user = userEvent.setup()
    renderPage()
    await screen.findByText('Tomatoe')

    await user.selectOptions(screen.getByLabelText('Sort ingredients'), 'most-used')

    // Tomato (5 meals) must come before Tomatoe (3), regardless of alphabet.
    const text = document.body.textContent ?? ''
    expect(text.indexOf('Tomato\u0000')).toBe(-1)
    const rows = screen.getAllByRole('button', { name: /^Rename / })
      .map((b) => b.getAttribute('aria-label'))
    expect(rows).toEqual(['Rename Tomato', 'Rename Tomatoe'])
  })

  it('lists ingredients with how many meals use them', async () => {
    renderPage()

    expect(await screen.findByText('Tomatoe')).toBeInTheDocument()
    expect(screen.getByText(/3 meals/)).toBeInTheDocument()
    expect(screen.getByText(/never used/)).toBeInTheDocument()
  })

  it('adds a new ingredient without any meal', async () => {
    const user = userEvent.setup()
    create.mockResolvedValue({ id: 'i-3', name: 'Sourdough', normalizedName: 'sourdough' })
    renderPage()
    await screen.findByText('Tomatoe')

    await user.type(screen.getByLabelText('Add an ingredient'), 'Sourdough')
    await user.click(screen.getByRole('button', { name: 'Add' }))

    await waitFor(() => expect(create).toHaveBeenCalledWith('Sourdough'))
  })

  it('renames an ingredient to fix a typo', async () => {
    const user = userEvent.setup()
    rename.mockResolvedValue({
      ingredient: { id: 'i-1', name: 'Tomatillo', normalizedName: 'tomatillo' },
      mergedFrom: null,
    })
    renderPage()
    await screen.findByText('Tomatoe')

    await user.click(screen.getByRole('button', { name: 'Rename Tomatoe' }))
    const input = screen.getByLabelText('New name for Tomatoe')
    await user.clear(input)
    await user.type(input, 'Tomatillo')
    await user.click(screen.getByRole('button', { name: 'Save' }))

    await waitFor(() => expect(rename).toHaveBeenCalledWith('i-1', 'Tomatillo'))
  })

  it('warns before a rename that would merge into an existing ingredient', async () => {
    const user = userEvent.setup()
    renderPage()
    await screen.findByText('Tomatoe')

    await user.click(screen.getByRole('button', { name: 'Rename Tomatoe' }))
    const input = screen.getByLabelText('New name for Tomatoe')
    await user.clear(input)
    await user.type(input, 'Tomato')

    // The user should know the two are about to become one, and what moves across.
    expect(await screen.findByText(/already exists/)).toHaveTextContent('3 meals')
  })

  it('asks for confirmation before deleting an ingredient still used by meals', async () => {
    const user = userEvent.setup()
    remove.mockRejectedValueOnce(new ApiError(409, 'That ingredient is used by 3 meals.'))
    renderPage()
    await screen.findByText('Tomatoe')

    await user.click(screen.getByRole('button', { name: 'Delete Tomatoe' }))

    expect(await screen.findByText(/Remove from 3/)).toBeInTheDocument()
    expect(remove).toHaveBeenCalledWith('i-1', false)

    remove.mockResolvedValueOnce(undefined)
    await user.click(screen.getByRole('button', { name: 'Delete anyway' }))
    await waitFor(() => expect(remove).toHaveBeenLastCalledWith('i-1', true))
  })
})
