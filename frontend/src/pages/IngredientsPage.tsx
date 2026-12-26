import { useState } from 'react'
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { ingredientApi } from '../api/endpoints'
import { ApiError } from '../api/client'
import type { IngredientUsage } from '../api/types'
import { normalizeIngredient } from '../lib/normalizeIngredient'
import { usePageTitle } from '../lib/usePageTitle'
import { Alert, Button, Card, EmptyState, Field, Input, PageHeader, Select, Spinner, cx } from '../components/ui'

function lastUsedLabel(iso: string | null): string {
  if (!iso) return 'never used'
  const days = Math.floor((Date.now() - new Date(iso).getTime()) / 86_400_000)
  if (days <= 0) return 'today'
  if (days === 1) return 'yesterday'
  if (days < 30) return `${days} days ago`
  if (days < 365) return `${Math.floor(days / 30)} months ago`
  return `${Math.floor(days / 365)} years ago`
}

function IngredientRow({
  ingredient,
  allNames,
  onRenamed,
}: {
  ingredient: IngredientUsage
  allNames: Map<string, string>
  onRenamed: (message: string) => void
}) {
  const queryClient = useQueryClient()
  const [editing, setEditing] = useState(false)
  const [draft, setDraft] = useState(ingredient.name)
  const [error, setError] = useState<string | null>(null)
  const [confirmingDelete, setConfirmingDelete] = useState(false)

  function refresh() {
    return queryClient.invalidateQueries()
  }

  const rename = useMutation({
    mutationFn: (name: string) => ingredientApi.rename(ingredient.id, name),
    onSuccess: async (result) => {
      setEditing(false)
      setError(null)
      await refresh()
      onRenamed(
        result.mergedFrom
          ? `Merged "${result.mergedFrom}" into "${result.ingredient.name}".`
          : `Renamed to "${result.ingredient.name}".`,
      )
    },
    onError: (caught: unknown) => {
      setError(
        caught instanceof ApiError
          ? (caught.fieldErrors.name ?? caught.message)
          : 'Could not rename. Please try again.',
      )
    },
  })

  const remove = useMutation({
    mutationFn: (force: boolean) => ingredientApi.remove(ingredient.id, force),
    onSuccess: async () => {
      setConfirmingDelete(false)
      await refresh()
      onRenamed(`Deleted "${ingredient.name}".`)
    },
    onError: (caught: unknown) => {
      // A 409 means it is still on past meals; that needs an explicit confirmation.
      if (caught instanceof ApiError && caught.status === 409) {
        setConfirmingDelete(true)
        setError(null)
        return
      }
      setError(caught instanceof ApiError ? caught.message : 'Could not delete. Please try again.')
    },
  })

  // Warn before a rename that will silently absorb another ingredient.
  const normalizedDraft = normalizeIngredient(draft)
  const mergeTarget =
    normalizedDraft !== ingredient.normalizedName ? allNames.get(normalizedDraft) : undefined

  if (editing) {
    return (
      <li className="flex flex-col gap-2 py-3">
        <div className="flex flex-wrap items-center gap-2">
          <Input
            aria-label={`New name for ${ingredient.name}`}
            autoFocus
            value={draft}
            onChange={(event) => setDraft(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === 'Enter') rename.mutate(draft)
              if (event.key === 'Escape') {
                setEditing(false)
                setDraft(ingredient.name)
                setError(null)
              }
            }}
            className="max-w-xs"
          />
          <Button onClick={() => rename.mutate(draft)} disabled={rename.isPending}>
            {rename.isPending ? 'Saving…' : 'Save'}
          </Button>
          <Button
            variant="secondary"
            onClick={() => {
              setEditing(false)
              setDraft(ingredient.name)
              setError(null)
            }}
          >
            Cancel
          </Button>
        </div>
        {mergeTarget && (
          <p className="text-xs text-band-constipated">
            “{mergeTarget}” already exists — saving will merge the two, moving{' '}
            {ingredient.mealCount} {ingredient.mealCount === 1 ? 'meal' : 'meals'} across.
          </p>
        )}
        {error && (
          <p role="alert" className="text-xs font-medium text-band-loose">
            {error}
          </p>
        )}
      </li>
    )
  }

  return (
    <li className="flex flex-wrap items-center gap-x-3 gap-y-1 py-3">
      <span className="min-w-0 flex-1">
        <span className="block truncate text-sm font-medium text-ink-900 dark:text-ink-50">
          {ingredient.name}
        </span>
        <span className="block text-xs text-ink-500 dark:text-ink-400">
          {ingredient.mealCount === 0
            ? 'not used in any meal yet'
            : `${ingredient.mealCount} ${ingredient.mealCount === 1 ? 'meal' : 'meals'} · last ${lastUsedLabel(ingredient.lastUsedAt)}`}
        </span>
      </span>

      {confirmingDelete ? (
        <span className="flex flex-wrap items-center gap-2">
          <span className="text-xs text-band-loose">
            Remove from {ingredient.mealCount}{' '}
            {ingredient.mealCount === 1 ? 'meal' : 'meals'}?
          </span>
          <Button variant="secondary" onClick={() => remove.mutate(true)} disabled={remove.isPending}>
            Delete anyway
          </Button>
          <Button variant="ghost" onClick={() => setConfirmingDelete(false)}>
            Keep
          </Button>
        </span>
      ) : (
        <span className="flex items-center gap-1">
          <Button
            variant="ghost"
            aria-label={`Rename ${ingredient.name}`}
            onClick={() => setEditing(true)}
          >
            Rename
          </Button>
          <Button
            variant="danger"
            aria-label={`Delete ${ingredient.name}`}
            onClick={() => remove.mutate(false)}
            disabled={remove.isPending}
          >
            Delete
          </Button>
        </span>
      )}

      {error && !confirmingDelete && (
        <p role="alert" className="w-full text-xs font-medium text-band-loose">
          {error}
        </p>
      )}
    </li>
  )
}

export function IngredientsPage() {
  usePageTitle('Ingredients')
  const queryClient = useQueryClient()
  const [newName, setNewName] = useState('')
  const [notice, setNotice] = useState<string | null>(null)
  const [addError, setAddError] = useState<string | null>(null)
  const [search, setSearch] = useState('')
  // Alphabetical is useless for finding the one ingredient worth tidying up once the
  // list is long; sorting by use or recency is how you actually find it.
  const [sort, setSort] = useState<'name' | 'most-used' | 'recent'>('name')

  const listQuery = useQuery({
    queryKey: ['ingredients', 'all'],
    queryFn: ingredientApi.listAll,
  })

  const add = useMutation({
    mutationFn: (name: string) => ingredientApi.create(name),
    onSuccess: async (created) => {
      setNewName('')
      setAddError(null)
      await queryClient.invalidateQueries()
      setNotice(`Added "${created.name}".`)
    },
    onError: (caught: unknown) => {
      setAddError(
        caught instanceof ApiError
          ? (caught.fieldErrors.name ?? caught.message)
          : 'Could not add that ingredient. Please try again.',
      )
    },
  })

  const ingredients = listQuery.data ?? []
  const allNames = new Map(ingredients.map((item) => [item.normalizedName, item.name]))
  const normalizedSearch = normalizeIngredient(search)
  const matching = normalizedSearch
    ? ingredients.filter((item) => item.normalizedName.includes(normalizedSearch))
    : ingredients

  const visible = [...matching].sort((a, b) => {
    if (sort === 'most-used') {
      return b.mealCount - a.mealCount || a.normalizedName.localeCompare(b.normalizedName)
    }
    if (sort === 'recent') {
      // Never-used ingredients have no date; they belong at the end, not the top.
      const left = a.lastUsedAt ? Date.parse(a.lastUsedAt) : -Infinity
      const right = b.lastUsedAt ? Date.parse(b.lastUsedAt) : -Infinity
      return right - left || a.normalizedName.localeCompare(b.normalizedName)
    }
    return a.normalizedName.localeCompare(b.normalizedName)
  })

  const existingMatch = allNames.get(normalizeIngredient(newName))

  return (
    <div className="mx-auto max-w-3xl">
      <PageHeader
        title="Ingredients"
        description="Your own vocabulary. Fix a spelling, merge two names for the same thing, or add something before you have eaten it. Renaming keeps the meals that already use it."
      />

      <Card className="mb-4">
        <form
          onSubmit={(event) => {
            event.preventDefault()
            if (newName.trim()) add.mutate(newName)
          }}
          className="flex flex-col gap-3"
        >
          <Field
            label="Add an ingredient"
            htmlFor="new-ingredient"
            error={addError ?? undefined}
            hint={
              existingMatch
                ? `"${existingMatch}" is already in your list.`
                : 'Capitalisation and spacing are tidied up automatically.'
            }
          >
            <div className="flex gap-2">
              <Input
                id="new-ingredient"
                placeholder="e.g. Sourdough bread"
                value={newName}
                onChange={(event) => {
                  setNewName(event.target.value)
                  setAddError(null)
                }}
              />
              <Button type="submit" disabled={add.isPending || !newName.trim()}>
                {add.isPending ? 'Adding…' : 'Add'}
              </Button>
            </div>
          </Field>
        </form>
      </Card>

      {notice && (
        <div className="mb-4">
          <Alert kind="success">{notice}</Alert>
        </div>
      )}

      <Card>
        <div className="mb-3 flex flex-wrap items-center justify-between gap-2">
          <h2 className="text-sm font-semibold text-ink-900 dark:text-ink-50">
            {ingredients.length} {ingredients.length === 1 ? 'ingredient' : 'ingredients'}
          </h2>
          {ingredients.length > 1 && (
            <div className="flex flex-wrap items-center gap-2">
              <Select
                aria-label="Sort ingredients"
                value={sort}
                onChange={(event) => setSort(event.target.value as typeof sort)}
                className={cx('w-auto!')}
              >
                <option value="name">A–Z</option>
                <option value="most-used">Most used</option>
                <option value="recent">Recently eaten</option>
              </Select>
              <Input
                aria-label="Filter ingredients"
                placeholder="Filter…"
                value={search}
                onChange={(event) => setSearch(event.target.value)}
                className={cx('w-36!')}
              />
            </div>
          )}
        </div>

        {listQuery.isPending && <Spinner label="Loading your ingredients" />}
        {listQuery.isError && <Alert>Could not load your ingredients. Please refresh.</Alert>}

        {listQuery.isSuccess && ingredients.length === 0 && (
          <EmptyState title="No ingredients yet">
            <p>Add one above, or they will be created as you log meals.</p>
          </EmptyState>
        )}

        {visible.length > 0 && (
          <ul className="divide-y divide-ink-100 dark:divide-ink-800">
            {visible.map((ingredient) => (
              <IngredientRow
                key={ingredient.id}
                ingredient={ingredient}
                allNames={allNames}
                onRenamed={setNotice}
              />
            ))}
          </ul>
        )}

        {listQuery.isSuccess && ingredients.length > 0 && visible.length === 0 && (
          <p className="py-6 text-center text-sm text-ink-500">Nothing matches “{search}”.</p>
        )}
      </Card>
    </div>
  )
}
