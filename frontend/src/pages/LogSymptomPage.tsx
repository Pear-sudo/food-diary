import { useEffect, useState } from 'react'
import { useLocation, useNavigate, useParams } from 'react-router-dom'
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { symptomApi } from '../api/endpoints'
import { ApiError } from '../api/client'
import type { SymptomEntryInput, SymptomTypeValue } from '../api/types'
import { DeleteEntryButton } from '../components/DeleteEntryButton'
import { fromLocalInputValue, isFutureInputValue, maxDateTimeFor, nowLocalInputValue, toLocalInputValue } from '../lib/datetime'
import { usePageTitle } from '../lib/usePageTitle'
import { useUnsavedChangesWarning } from '../lib/useUnsavedChangesWarning'
import { Alert, Button, Card, Field, Input, PageHeader, Select, Spinner, Textarea, cx } from '../components/ui'

const severityLabels = ['Barely noticeable', 'Mild', 'Moderate', 'Bad', 'Severe']

/** Serves both /symptoms/new and /symptoms/:id/edit. */
/** Everything the user can change, as one comparable value. */
function snapshotOf(
  symptomType: string,
  severity: number,
  occurredAt: string,
  notes: string,
): string {
  return JSON.stringify({ symptomType, severity, occurredAt, notes })
}

export function LogSymptomPage() {
  const navigate = useNavigate()
  const location = useLocation()
  const queryClient = useQueryClient()
  // Where to go when this form is done. Set by the timeline so that its date filter
  // survives the round trip; falls back to the unfiltered timeline.
  const returnTo = (location.state as { from?: string } | null)?.from ?? '/timeline'
  const { id } = useParams<{ id: string }>()
  const isEdit = Boolean(id)
  usePageTitle(isEdit ? 'Edit symptom' : 'Log a symptom')

  const typesQuery = useQuery({
    queryKey: ['symptom-types'],
    queryFn: symptomApi.types,
    staleTime: Infinity,
  })

  const existing = useQuery({
    queryKey: ['symptom-entry', id],
    queryFn: () => symptomApi.get(id!),
    enabled: isEdit,
  })

  const [symptomType, setSymptomType] = useState<SymptomTypeValue>('BLOATING')
  const [severity, setSeverity] = useState(3)
  const [occurredAt, setOccurredAt] = useState(nowLocalInputValue())
  const [notes, setNotes] = useState('')
  const [formError, setFormError] = useState<string | null>(null)
  const [fieldErrors, setFieldErrors] = useState<Record<string, string>>({})
  // What the form looked like when last seeded; anything else means unsaved work.
  const [baseline, setBaseline] = useState<string | null>(null)

  useEffect(() => {
    const entry = existing.data
    if (!entry) return
    setSymptomType(entry.symptomType)
    setSeverity(entry.severity)
    setOccurredAt(toLocalInputValue(new Date(entry.occurredAt)))
    setNotes(entry.notes ?? '')
    setBaseline(
      snapshotOf(
        entry.symptomType,
        entry.severity,
        toLocalInputValue(new Date(entry.occurredAt)),
        entry.notes ?? '',
      ),
    )
  }, [existing.data])

  // A new entry starts from its defaults.
  useEffect(() => {
    if (!isEdit) setBaseline(snapshotOf(symptomType, severity, occurredAt, ''))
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
    mutationFn: (input: SymptomEntryInput) =>
      isEdit ? symptomApi.update(id!, input) : symptomApi.create(input),
    onSuccess: async () => {
      await queryClient.invalidateQueries()
      navigate(returnTo)
    },
    onError: handleApiError,
  })

  const remove = useMutation({
    mutationFn: () => symptomApi.remove(id!),
    onSuccess: () => {
      // Leave before invalidating. This page holds a query for the entry that was
      // just deleted, and awaiting a refetch of it would block on a 404 and strand
      // the button on "Deleting...".
      queryClient.removeQueries({ queryKey: ['symptom-entry', id] })
      navigate(returnTo)
      void queryClient.invalidateQueries()
    },
    onError: handleApiError,
  })

  const current = snapshotOf(symptomType, severity, occurredAt, notes)
  useUnsavedChangesWarning(baseline !== null && current !== baseline && !save.isPending)

  function handleSubmit(event: React.FormEvent) {
    event.preventDefault()
    setFormError(null)
    setFieldErrors({})
    save.mutate({
      occurredAt: fromLocalInputValue(occurredAt),
      symptomType,
      severity,
      notes: notes.trim() || null,
    })
  }

  if (isEdit && existing.isPending) {
    return <Spinner label="Loading this symptom" />
  }
  if (isEdit && existing.isError) {
    return <Alert>Could not load that symptom. It may have been deleted.</Alert>
  }

  return (
    <div className="mx-auto max-w-2xl">
      <PageHeader
        title={isEdit ? 'Edit symptom' : 'Log a symptom'}
        description={
          isEdit
            ? 'Correct the symptom, how bad it was, or when it happened.'
            : 'Symptoms sit on the same timeline as meals and bowel movements, so you can see what clustered together.'
        }
      />
      <Card>
        <form onSubmit={handleSubmit} className="flex flex-col gap-5">
          {formError && <Alert>{formError}</Alert>}

          <div className="grid gap-4 sm:grid-cols-2">
            <Field label="Symptom" htmlFor="symptom-type">
              <Select
                id="symptom-type"
                value={symptomType}
                onChange={(event) => setSymptomType(event.target.value as SymptomTypeValue)}
              >
                {(typesQuery.data ?? []).map((type) => (
                  <option key={type.value} value={type.value}>
                    {type.label}
                  </option>
                ))}
              </Select>
            </Field>
            <Field
              label="When"
              htmlFor="symptom-time"
              error={
                fieldErrors.occurredAt ??
                (isFutureInputValue(occurredAt)
                  ? 'That is in the future — did you mean AM rather than PM?'
                  : undefined)
              }
            >
              <Input
                id="symptom-time"
                type="datetime-local"
                required
                max={maxDateTimeFor(occurredAt)}
                value={occurredAt}
                onChange={(event) => setOccurredAt(event.target.value)}
              />
            </Field>
          </div>

          <Field label="How bad was it?">
            <div className="flex flex-wrap gap-2">
              {severityLabels.map((label, index) => {
                const level = index + 1
                return (
                  <button
                    key={label}
                    type="button"
                    onClick={() => setSeverity(level)}
                    aria-pressed={severity === level}
                    className={cx(
                      'flex-1 rounded-lg border px-3 py-2 text-xs font-medium transition-colors',
                      severity === level
                        ? 'border-accent-500 bg-accent-50 text-accent-700 dark:bg-accent-700/25 dark:text-accent-100'
                        : 'border-ink-200 text-ink-600 hover:bg-ink-100 dark:border-ink-700 dark:text-ink-300 dark:hover:bg-ink-800',
                    )}
                  >
                    <span className="block text-sm font-semibold">{level}</span>
                    <span className="block">{label}</span>
                  </button>
                )
              })}
            </div>
          </Field>

          <Field label="Notes" htmlFor="symptom-notes" hint="Optional.">
            <Textarea
              id="symptom-notes"
              value={notes}
              onChange={(event) => setNotes(event.target.value)}
            />
          </Field>

          <div className="flex flex-wrap items-center gap-3">
            <Button type="submit" disabled={save.isPending}>
              {save.isPending ? 'Saving…' : isEdit ? 'Save changes' : 'Save symptom'}
            </Button>
            <Button type="button" variant="secondary" onClick={() => navigate(returnTo)}>
              Cancel
            </Button>
            {isEdit && (
              <span className="ml-auto">
                <DeleteEntryButton
                  label="symptom"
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
