import { useEffect, useState } from 'react'
import { useLocation, useNavigate, useParams } from 'react-router-dom'
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { stoolApi } from '../api/endpoints'
import { ApiError } from '../api/client'
import type { StoolEntryInput } from '../api/types'
import { BristolSelector } from '../components/BristolSelector'
import { DeleteEntryButton } from '../components/DeleteEntryButton'
import { fromLocalInputValue, isFutureInputValue, maxDateTimeFor, nowLocalInputValue, toLocalInputValue } from '../lib/datetime'
import { usePageTitle } from '../lib/usePageTitle'
import { useUnsavedChangesWarning } from '../lib/useUnsavedChangesWarning'
import { Alert, Button, Card, Field, Input, PageHeader, Spinner, Textarea } from '../components/ui'

/** Serves both /stool/new and /stool/:id/edit. */
/** Everything the user can change, as one comparable value. */
function snapshotOf(
  bristolTypes: number[],
  occurredAt: string,
  urgency: string,
  hadBlood: boolean,
  notes: string,
): string {
  // Sorted, because the order they were picked in means nothing.
  const types = [...bristolTypes].sort()
  return JSON.stringify({ types, occurredAt, urgency, hadBlood, notes })
}

export function LogStoolPage() {
  const navigate = useNavigate()
  const location = useLocation()
  const queryClient = useQueryClient()
  // Where to go when this form is done. Set by the timeline so that its date filter
  // survives the round trip; falls back to the unfiltered timeline.
  const returnTo = (location.state as { from?: string } | null)?.from ?? '/timeline'
  const { id } = useParams<{ id: string }>()
  const isEdit = Boolean(id)
  usePageTitle(isEdit ? 'Edit entry' : 'Log a bowel movement')

  const scaleQuery = useQuery({
    queryKey: ['bristol-scale'],
    queryFn: stoolApi.scale,
    // The clinical scale never changes during a session.
    staleTime: Infinity,
  })

  const existing = useQuery({
    queryKey: ['stool-entry', id],
    queryFn: () => stoolApi.get(id!),
    enabled: isEdit,
  })

  const [bristolTypes, setBristolTypes] = useState<number[]>([])
  const [occurredAt, setOccurredAt] = useState(nowLocalInputValue())
  const [urgency, setUrgency] = useState('')
  const [hadBlood, setHadBlood] = useState(false)
  const [notes, setNotes] = useState('')
  const [formError, setFormError] = useState<string | null>(null)
  const [fieldErrors, setFieldErrors] = useState<Record<string, string>>({})
  // What the form looked like when last seeded; anything else means unsaved work.
  const [baseline, setBaseline] = useState<string | null>(null)

  useEffect(() => {
    const entry = existing.data
    if (!entry) return
    const types = entry.bristolTypes.map((info) => info.type)
    // Absent, not null, when it was never filled in.
    const storedUrgency = entry.urgency?.toString() ?? ''
    setBristolTypes(types)
    setOccurredAt(toLocalInputValue(new Date(entry.occurredAt)))
    setUrgency(storedUrgency)
    setHadBlood(entry.hadBlood)
    setNotes(entry.notes ?? '')
    setBaseline(
      snapshotOf(
        types,
        toLocalInputValue(new Date(entry.occurredAt)),
        storedUrgency,
        entry.hadBlood,
        entry.notes ?? '',
      ),
    )
  }, [existing.data])

  // A new entry starts from its defaults.
  useEffect(() => {
    if (!isEdit) setBaseline(snapshotOf([], occurredAt, '', false, ''))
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
    mutationFn: (input: StoolEntryInput) =>
      isEdit ? stoolApi.update(id!, input) : stoolApi.create(input),
    onSuccess: async () => {
      await queryClient.invalidateQueries()
      navigate(returnTo)
    },
    onError: handleApiError,
  })

  const remove = useMutation({
    mutationFn: () => stoolApi.remove(id!),
    onSuccess: () => {
      // Leave before invalidating. This page holds a query for the entry that was
      // just deleted, and awaiting a refetch of it would block on a 404 and strand
      // the button on "Deleting...".
      queryClient.removeQueries({ queryKey: ['stool-entry', id] })
      navigate(returnTo)
      void queryClient.invalidateQueries()
    },
    onError: handleApiError,
  })

  const current = snapshotOf(bristolTypes, occurredAt, urgency, hadBlood, notes)
  useUnsavedChangesWarning(baseline !== null && current !== baseline && !save.isPending)

  function handleSubmit(event: React.FormEvent) {
    event.preventDefault()
    setFormError(null)
    setFieldErrors({})

    if (bristolTypes.length === 0) {
      setFormError('Choose the type that looks closest.')
      return
    }

    save.mutate({
      occurredAt: fromLocalInputValue(occurredAt),
      bristolTypes,
      urgency: urgency === '' ? null : Number(urgency),
      hadBlood,
      notes: notes.trim() || null,
    })
  }

  if (isEdit && existing.isPending) {
    return <Spinner label="Loading this entry" />
  }
  if (isEdit && existing.isError) {
    return <Alert>Could not load that entry. It may have been deleted.</Alert>
  }

  return (
    <div className="mx-auto max-w-2xl">
      <PageHeader
        title={isEdit ? 'Edit entry' : 'Log a bowel movement'}
        description={
          isEdit
            ? 'Correct the type, the time, or anything else you got wrong.'
            : 'Recorded on the Bristol stool scale, the seven-type classification used clinically. Types 3 and 4 are considered normal; 1-2 lean constipated and 5-7 lean loose.'
        }
      />
      <Card>
        <form onSubmit={handleSubmit} className="flex flex-col gap-5">
          {formError && <Alert>{formError}</Alert>}

          <Field
            label="Which type was it?"
            error={fieldErrors.bristolTypes}
            hint="Choose two if it was in between or mixed. Tap a type again to remove it."
          >
            {scaleQuery.isPending ? (
              <Spinner label="Loading the scale" />
            ) : scaleQuery.isError ? (
              <Alert>Could not load the Bristol scale. Please refresh.</Alert>
            ) : (
              <BristolSelector
                scale={scaleQuery.data ?? []}
                value={bristolTypes}
                onChange={setBristolTypes}
              />
            )}
          </Field>

          <div className="grid gap-4 sm:grid-cols-2">
            <Field
              label="When"
              htmlFor="stool-time"
              error={
                fieldErrors.occurredAt ??
                (isFutureInputValue(occurredAt)
                  ? 'That is in the future — did you mean AM rather than PM?'
                  : undefined)
              }
            >
              <Input
                id="stool-time"
                type="datetime-local"
                required
                max={maxDateTimeFor(occurredAt)}
                value={occurredAt}
                onChange={(event) => setOccurredAt(event.target.value)}
              />
            </Field>
            <Field
              label="Urgency"
              htmlFor="stool-urgency"
              error={fieldErrors.urgency}
              hint="Optional — 1 is no rush, 5 is could not wait."
            >
              <Input
                id="stool-urgency"
                type="number"
                min={1}
                max={5}
                placeholder="1-5"
                value={urgency}
                onChange={(event) => setUrgency(event.target.value)}
              />
            </Field>
          </div>

          <label className="flex items-start gap-3 rounded-lg border border-ink-200 p-3 dark:border-ink-700">
            <input
              type="checkbox"
              checked={hadBlood}
              onChange={(event) => setHadBlood(event.target.checked)}
              className="mt-0.5 size-4 accent-[var(--color-accent-600)]"
            />
            <span>
              <span className="block text-sm font-medium text-ink-800 dark:text-ink-100">
                Blood was present
              </span>
              <span className="block text-xs text-ink-500 dark:text-ink-400">
                Worth recording so it is not forgotten. Tell your doctor about this
                promptly rather than waiting for your next appointment.
              </span>
            </span>
          </label>

          <Field
            label="Notes"
            htmlFor="stool-notes"
            hint="Optional — pain, straining, anything you noticed."
          >
            <Textarea
              id="stool-notes"
              value={notes}
              onChange={(event) => setNotes(event.target.value)}
            />
          </Field>

          <div className="flex flex-wrap items-center gap-3">
            <Button type="submit" disabled={save.isPending}>
              {save.isPending ? 'Saving…' : isEdit ? 'Save changes' : 'Save entry'}
            </Button>
            <Button type="button" variant="secondary" onClick={() => navigate(returnTo)}>
              Cancel
            </Button>
            {isEdit && (
              <span className="ml-auto">
                <DeleteEntryButton
                  label="entry"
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
