import { useEffect, useState } from 'react'
import { useLocation, useNavigate, useParams } from 'react-router-dom'
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { mealApi } from '../api/endpoints'
import { ApiError } from '../api/client'
import type { MealInput, MealType } from '../api/types'
import { IngredientCombobox } from '../components/IngredientCombobox'
import type { SelectedIngredient } from '../components/IngredientCombobox'
import { DeleteEntryButton } from '../components/DeleteEntryButton'
import { fromLocalInputValue, isFutureInputValue, maxDateTimeFor, nowLocalInputValue, toLocalInputValue } from '../lib/datetime'
import { usePageTitle } from '../lib/usePageTitle'
import { useUnsavedChangesWarning } from '../lib/useUnsavedChangesWarning'
import { Alert, Button, Card, Field, Input, PageHeader, Select, Spinner, Textarea } from '../components/ui'

const mealTypes: { value: MealType; label: string }[] = [
  { value: 'BREAKFAST', label: 'Breakfast' },
  { value: 'LUNCH', label: 'Lunch' },
  { value: 'DINNER', label: 'Dinner' },
  { value: 'SNACK', label: 'Snack' },
  { value: 'DRINK', label: 'Drink' },
]

/** Serves both /meals/new and /meals/:id/edit; the presence of an id picks the mode. */
/** Everything the user can change, as one comparable value. */
function snapshotOf(
  mealType: string,
  eatenAt: string,
  notes: string,
  ingredients: [string, string][],
): string {
  return JSON.stringify({ mealType, eatenAt, notes, ingredients })
}

export function LogMealPage() {
  const navigate = useNavigate()
  const location = useLocation()
  const queryClient = useQueryClient()
  // Where to go when this form is done. Set by the timeline so that its date filter
  // survives the round trip; falls back to the unfiltered timeline.
  const returnTo = (location.state as { from?: string } | null)?.from ?? '/timeline'
  const { id } = useParams<{ id: string }>()
  const isEdit = Boolean(id)
  usePageTitle(isEdit ? 'Edit meal' : 'Log a meal')

  const [mealType, setMealType] = useState<MealType>('LUNCH')
  const [eatenAt, setEatenAt] = useState(nowLocalInputValue())
  const [notes, setNotes] = useState('')
  const [ingredients, setIngredients] = useState<SelectedIngredient[]>([])
  const [formError, setFormError] = useState<string | null>(null)
  const [fieldErrors, setFieldErrors] = useState<Record<string, string>>({})
  // What the form looked like when it was last seeded: the defaults for a new meal,
  // or the stored meal when editing. Anything different means unsaved work.
  const [baseline, setBaseline] = useState<string | null>(null)

  const existing = useQuery({
    queryKey: ['meal', id],
    queryFn: () => mealApi.get(id!),
    enabled: isEdit,
  })

  // Seed the form once the entry arrives. Keyed on the loaded object so a refetch
  // does not clobber edits the user has already made.
  useEffect(() => {
    const meal = existing.data
    if (!meal) return
    setMealType(meal.mealType)
    setEatenAt(toLocalInputValue(new Date(meal.eatenAt)))
    setNotes(meal.notes ?? '')
    setIngredients(
      meal.ingredients.map((item) => ({
        id: item.ingredient.id,
        name: item.ingredient.name,
        normalized: item.ingredient.normalizedName,
        quantityNote: item.quantityNote ?? undefined,
        isNew: false,
      })),
    )
    setBaseline(
      snapshotOf(meal.mealType, toLocalInputValue(new Date(meal.eatenAt)), meal.notes ?? '',
        meal.ingredients.map((item) => [item.ingredient.id, item.quantityNote ?? ''])),
    )
  }, [existing.data])

  // A new meal starts from its defaults.
  useEffect(() => {
    if (!isEdit) setBaseline(snapshotOf(mealType, eatenAt, notes, []))
    // Only on mount: later changes are exactly what we are trying to detect.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [isEdit])


  function handleApiError(error: unknown) {
    if (error instanceof ApiError) {
      setFieldErrors(error.fieldErrors)
      if (Object.keys(error.fieldErrors).length === 0) setFormError(error.message)
    } else {
      setFormError('Could not reach the server. Please try again.')
    }
  }

  const save = useMutation({
    mutationFn: (input: MealInput) => (isEdit ? mealApi.update(id!, input) : mealApi.create(input)),
    onSuccess: async () => {
      await queryClient.invalidateQueries()
      navigate(returnTo)
    },
    onError: handleApiError,
  })

  const remove = useMutation({
    mutationFn: () => mealApi.remove(id!),
    onSuccess: () => {
      // Leave before invalidating. This page holds a query for the entry that was
      // just deleted, and awaiting a refetch of it would block on a 404 and strand
      // the button on "Deleting...".
      queryClient.removeQueries({ queryKey: ['meal', id] })
      navigate(returnTo)
      void queryClient.invalidateQueries()
    },
    onError: handleApiError,
  })

  const current = snapshotOf(
    mealType,
    eatenAt,
    notes,
    ingredients.map((item) => [item.id, item.quantityNote ?? '']),
  )
  useUnsavedChangesWarning(baseline !== null && current !== baseline && !save.isPending)

  function handleSubmit(event: React.FormEvent) {
    event.preventDefault()
    setFormError(null)
    setFieldErrors({})

    if (ingredients.length === 0) {
      setFormError('Add at least one ingredient so this meal can be compared with others.')
      return
    }

    save.mutate({
      mealType,
      eatenAt: fromLocalInputValue(eatenAt),
      notes: notes.trim() || null,
      ingredients: ingredients.map((item) => ({
        name: item.name,
        quantityNote: item.quantityNote?.trim() || null,
      })),
    })
  }

  if (isEdit && existing.isPending) {
    return <Spinner label="Loading this meal" />
  }
  if (isEdit && existing.isError) {
    return <Alert>Could not load that meal. It may have been deleted.</Alert>
  }

  return (
    <div className="mx-auto max-w-2xl">
      <PageHeader
        title={isEdit ? 'Edit meal' : 'Log a meal'}
        description={
          isEdit
            ? 'Correct anything you got wrong, or add an ingredient you forgot.'
            : 'Record what you actually consumed. A meal is just its ingredients — no need to name the dish.'
        }
      />
      <Card>
        <form onSubmit={handleSubmit} className="flex flex-col gap-5">
          {formError && <Alert>{formError}</Alert>}

          <div className="grid gap-4 sm:grid-cols-2">
            <Field label="Meal" htmlFor="meal-type">
              <Select
                id="meal-type"
                autoFocus
                value={mealType}
                onChange={(event) => setMealType(event.target.value as MealType)}
              >
                {mealTypes.map((option) => (
                  <option key={option.value} value={option.value}>
                    {option.label}
                  </option>
                ))}
              </Select>
            </Field>
            <Field
              label="When"
              htmlFor="meal-time"
              error={
                fieldErrors.eatenAt ??
                (isFutureInputValue(eatenAt)
                  ? 'That is in the future — did you mean AM rather than PM?'
                  : undefined)
              }
            >
              <Input
                id="meal-time"
                type="datetime-local"
                required
                // Browsers flag an out-of-range value, catching the AM/PM slip here
                // rather than after it has been saved.
                max={maxDateTimeFor(eatenAt)}
                value={eatenAt}
                onChange={(event) => setEatenAt(event.target.value)}
              />
            </Field>
          </div>

          <Field label="Ingredients" htmlFor="meal-ingredients" error={fieldErrors.ingredients}>
            <IngredientCombobox
              id="meal-ingredients"
              value={ingredients}
              onChange={setIngredients}
              onIngredientCreated={() => {
                void queryClient.invalidateQueries({ queryKey: ['ingredients'] })
              }}
            />
          </Field>

          <Field
            label="Notes"
            htmlFor="meal-notes"
            hint="Optional — how it was cooked, where you ate, anything unusual."
          >
            <Textarea
              id="meal-notes"
              value={notes}
              onChange={(event) => setNotes(event.target.value)}
            />
          </Field>

          <div className="flex flex-wrap items-center gap-3">
            <Button type="submit" disabled={save.isPending}>
              {save.isPending ? 'Saving…' : isEdit ? 'Save changes' : 'Save meal'}
            </Button>
            <Button type="button" variant="secondary" onClick={() => navigate(returnTo)}>
              Cancel
            </Button>
            {isEdit && (
              <span className="ml-auto">
                <DeleteEntryButton
                  label="meal"
                  pending={remove.isPending}
                  onConfirm={() => remove.mutate()}
                />
              </span>
            )}
          </div>
        </form>
      </Card>
    </div>
  )
}
