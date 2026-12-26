import { useState } from 'react'
import { render, screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { IngredientCombobox } from '../IngredientCombobox'
import type { SelectedIngredient } from '../IngredientCombobox'
import { ingredientApi } from '../../api/endpoints'

vi.mock('../../api/endpoints', () => ({
  ingredientApi: { autocomplete: vi.fn(), create: vi.fn() },
}))

const autocomplete = vi.mocked(ingredientApi.autocomplete)
const create = vi.mocked(ingredientApi.create)

/** Renders the combobox with real state so chips actually accumulate. */
function Harness({ initial = [] }: { initial?: SelectedIngredient[] }) {
  const [value, setValue] = useState<SelectedIngredient[]>(initial)
  return <IngredientCombobox value={value} onChange={setValue} />
}

describe('IngredientCombobox', () => {
  beforeEach(() => {
    autocomplete.mockReset()
    create.mockReset()
    // A brand-new ingredient is persisted the moment it is added.
    create.mockImplementation(async (name: string) => ({
      id: `created-${name}`,
      name,
      normalizedName: name.trim().replace(/\s+/g, ' ').replace(/[.,;:!?]+$/, '').toLowerCase(),
    }))
    autocomplete.mockResolvedValue([
      { id: '1', name: 'Olive Oil', normalizedName: 'olive oil' },
      { id: '2', name: 'Onion', normalizedName: 'onion' },
    ])
  })

  it('offers previously logged ingredients and adds the chosen one as a chip', async () => {
    const user = userEvent.setup()
    render(<Harness />)

    await user.type(screen.getByRole('combobox'), 'oli')
    const option = await screen.findByRole('option', { name: /Olive Oil/ })
    await user.click(option)

    expect(await screen.findByRole('button', { name: 'Remove Olive Oil' })).toBeInTheDocument()
    // Chosen from the existing list, so it is not flagged as new.
    expect(screen.queryByText('new')).not.toBeInTheDocument()
  })

  it('saves an unrecognised name to the vocabulary immediately, not on meal save', async () => {
    const user = userEvent.setup()
    autocomplete.mockResolvedValue([])
    render(<Harness />)

    await user.type(screen.getByRole('combobox'), 'Jackfruit')
    await user.keyboard('{Enter}')

    expect(await screen.findByRole('button', { name: 'Remove Jackfruit' })).toBeInTheDocument()
    expect(screen.getByText('new')).toBeInTheDocument()
    // The ingredient exists server-side even if this meal is abandoned.
    expect(create).toHaveBeenCalledWith('Jackfruit')
  })

  it('picking an existing suggestion does not create a duplicate ingredient', async () => {
    const user = userEvent.setup()
    render(<Harness />)

    await user.type(screen.getByRole('combobox'), 'oli')
    await user.click(await screen.findByRole('option', { name: /Olive Oil/ }))

    await screen.findByRole('button', { name: 'Remove Olive Oil' })
    expect(create).not.toHaveBeenCalled()
  })

  it('reports a failure to save a new ingredient instead of showing a phantom chip', async () => {
    const user = userEvent.setup()
    autocomplete.mockResolvedValue([])
    create.mockRejectedValue(new Error('network down'))
    render(<Harness />)

    await user.type(screen.getByRole('combobox'), 'Durian')
    await user.keyboard('{Enter}')

    expect(await screen.findByRole('alert')).toHaveTextContent('Could not save')
    expect(screen.queryByRole('button', { name: 'Remove Durian' })).not.toBeInTheDocument()
  })

  it('refuses a duplicate that differs only by casing, spacing or punctuation', async () => {
    const user = userEvent.setup()
    autocomplete.mockResolvedValue([])
    render(
      <Harness initial={[{ id: 'i-olive', name: 'Olive Oil', normalized: 'olive oil', isNew: false }]} />,
    )

    await user.type(screen.getByRole('combobox'), '  olive   OIL. ')
    await user.keyboard('{Enter}')

    expect(await screen.findByRole('alert')).toHaveTextContent('is already on this meal')
    // Still exactly one chip.
    expect(screen.getAllByRole('button', { name: /^Remove / })).toHaveLength(1)
  })

  it('hides suggestions that are already selected', async () => {
    const user = userEvent.setup()
    render(<Harness initial={[{ id: 'i-onion', name: 'Onion', normalized: 'onion', isNew: false }]} />)

    await user.type(screen.getByRole('combobox'), 'o')

    await waitFor(() => expect(autocomplete).toHaveBeenCalled())
    expect(await screen.findByRole('option', { name: /Olive Oil/ })).toBeInTheDocument()
    expect(screen.queryByRole('option', { name: /Onion.*logged before/ })).not.toBeInTheDocument()
  })

  it('removes the last chip when Backspace is pressed in an empty box', async () => {
    const user = userEvent.setup()
    autocomplete.mockResolvedValue([])
    render(
      <Harness
        initial={[
          { id: 'i-tomato', name: 'Tomato', normalized: 'tomato', isNew: false },
          { id: 'i-basil', name: 'Basil', normalized: 'basil', isNew: false },
        ]}
      />,
    )

    await user.click(screen.getByRole('combobox'))
    await user.keyboard('{Backspace}')

    await waitFor(() =>
      expect(screen.queryByRole('button', { name: 'Remove Basil' })).not.toBeInTheDocument(),
    )
    expect(screen.getByRole('button', { name: 'Remove Tomato' })).toBeInTheDocument()
  })
})
