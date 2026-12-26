import { useMemo } from 'react'
import { Link, useLocation } from 'react-router-dom'
import { useRangeParam } from '../lib/useRangeParam'
import { useQuery } from '@tanstack/react-query'
import { diaryApi } from '../api/endpoints'
import type { TimelineEvent } from '../api/types'
import { BandPill } from '../components/BristolSelector'
import { RangePicker } from '../components/RangePicker'
import { dayKey, daysBetween, formatDay, formatTime, rangeStart } from '../lib/datetime'
import { usePageTitle } from '../lib/usePageTitle'
import { Alert, Button, Card, EmptyState, PageHeader, Spinner, cx } from '../components/ui'

const kindStyles: Record<TimelineEvent['kind'], string> = {
  MEAL: 'bg-accent-500',
  STOOL: 'bg-band-loose',
  SYMPTOM: 'bg-band-constipated',
}

/** Where the edit form for a given event lives. */
function editPath(event: TimelineEvent): string | null {
  if (event.kind === 'MEAL' && event.meal) return `/meals/${event.meal.id}/edit`
  if (event.kind === 'STOOL' && event.stool) return `/stool/${event.stool.id}/edit`
  if (event.kind === 'SYMPTOM' && event.symptom) return `/symptoms/${event.symptom.id}/edit`
  return null
}

function describe(event: TimelineEvent): string {
  if (event.kind === 'MEAL') return 'meal'
  if (event.kind === 'STOOL') return 'bowel movement'
  return 'symptom'
}

function EventRow({ event }: { event: TimelineEvent }) {
  const href = editPath(event)
  const location = useLocation()
  // Entries written down well after the fact are worth marking, so the reader knows
  // the timing is recalled rather than recorded at the time.
  const backfilledDays = daysBetween(event.occurredAt, event.loggedAt)
  return (
    <li className="group flex gap-3 py-3">
      <div className="flex w-14 shrink-0 flex-col items-end pt-0.5">
        <time className="text-xs tabular-nums text-ink-500 dark:text-ink-400">
          {formatTime(event.occurredAt)}
        </time>
        {backfilledDays >= 1 && (
          <span
            className="text-[10px] text-ink-400"
            title={`Logged ${backfilledDays} day${backfilledDays === 1 ? '' : 's'} afterwards`}
          >
            +{backfilledDays}d
          </span>
        )}
      </div>
      <span
        aria-hidden
        className={cx('mt-1.5 size-2 shrink-0 rounded-full', kindStyles[event.kind])}
      />
      <div className="min-w-0 flex-1">
        {event.kind === 'MEAL' && event.meal && (
          <>
            <p className="text-sm font-medium text-ink-900 capitalize dark:text-ink-50">
              {event.meal.mealType.toLowerCase()}
              <span className="ml-2 text-xs font-normal normal-case text-ink-400">
                {event.meal.ingredients.length}{' '}
                {event.meal.ingredients.length === 1 ? 'ingredient' : 'ingredients'}
              </span>
            </p>
            {event.meal.ingredients.length > 0 && (
              <ul className="mt-1.5 flex flex-wrap gap-1">
                {event.meal.ingredients.map((item) => (
                  <li
                    key={item.ingredient.id}
                    className="rounded-full bg-ink-100 px-2 py-0.5 text-xs text-ink-600 dark:bg-ink-800 dark:text-ink-300"
                  >
                    {item.ingredient.name}
                    {item.quantityNote && (
                      <span className="text-ink-400"> · {item.quantityNote}</span>
                    )}
                  </li>
                ))}
              </ul>
            )}
            {event.meal.notes && (
              <p className="mt-1.5 text-xs text-ink-500 dark:text-ink-400">{event.meal.notes}</p>
            )}
          </>
        )}

        {event.kind === 'STOOL' && event.stool && (
          <>
            <p className="flex flex-wrap items-center gap-2 text-sm font-medium text-ink-900 dark:text-ink-50">
              Bristol type {event.stool.bristolTypes.map((info) => info.type).join(' + ')}
              <span className="font-normal text-ink-600 dark:text-ink-300">
                — {event.stool.bristolTypes.map((info) => info.label).join(' / ')}
              </span>
              {[...new Set(event.stool.bristolTypes.map((info) => info.band))].map((band) => (
                <BandPill key={band} band={band} />
              ))}
            </p>
            <p className="mt-1 text-xs text-ink-500 dark:text-ink-400">
              {[
                event.stool.urgency ? `urgency ${event.stool.urgency}/5` : null,
                event.stool.hadBlood ? 'blood present' : null,
                event.stool.notes,
              ]
                .filter(Boolean)
                .join(' · ')}
            </p>
          </>
        )}

        {event.kind === 'SYMPTOM' && event.symptom && (
          <>
            <p className="text-sm font-medium text-ink-900 dark:text-ink-50">
              {event.symptom.label}
              <span className="ml-2 text-xs font-normal text-ink-500">
                severity {event.symptom.severity}/5
              </span>
            </p>
            {event.symptom.notes && (
              <p className="mt-1 text-xs text-ink-500 dark:text-ink-400">{event.symptom.notes}</p>
            )}
          </>
        )}
      </div>

      {href && (
        // Always in the DOM for keyboard and touch users; it only fades in on hover
        // so a long timeline does not read as a wall of buttons.
        <Link
          to={href}
          // Carry the current view along so saving or cancelling returns to the same
          // filtered timeline rather than resetting it.
          state={{ from: `${location.pathname}${location.search}` }}
          aria-label={`Edit this ${describe(event)}`}
          // Visible by default. Only devices that actually have a pointer get the
          // fade-in on hover -- a touch screen has no hover state, so the previous
          // opacity-0 left this permanently invisible on a phone.
          className="shrink-0 self-start rounded-md px-2 py-1 text-xs font-medium text-ink-400 transition hover:bg-ink-100 hover:text-ink-800 focus-visible:opacity-100 dark:hover:bg-ink-800 dark:hover:text-ink-100 [@media(hover:hover)]:opacity-0 [@media(hover:hover)]:group-hover:opacity-100"
        >
          Edit
        </Link>
      )}
    </li>
  )
}

export function TimelinePage() {
  usePageTitle('Your diary')
  // Defaults to everything: a diary is written from memory, so entries land at all
  // sorts of dates and none of them should be hidden by a window the user did not pick.
  // Held in the URL so a refresh does not silently reset it.
  const [days, setDays] = useRangeParam(0)
  const from = useMemo(() => rangeStart(days), [days])

  const timelineQuery = useQuery({
    queryKey: ['timeline', days],
    queryFn: () => diaryApi.timeline({ from }),
  })

  // The API returns a flat, newest-first list; grouping by local day happens here so
  // the boundaries match the viewer's own clock rather than UTC.
  const grouped = useMemo(() => {
    const groups = new Map<string, TimelineEvent[]>()
    for (const event of timelineQuery.data ?? []) {
      const key = dayKey(event.occurredAt)
      const bucket = groups.get(key)
      if (bucket) bucket.push(event)
      else groups.set(key, [event])
    }
    return [...groups.entries()]
  }, [timelineQuery.data])

  return (
    <div>
      <div className="mb-6 flex flex-wrap items-end justify-between gap-4">
        <PageHeader
          title="Your diary"
          description="Meals, bowel movements and symptoms in one chronological record. Select Edit on any entry to correct or remove it."
        />
        <div className="mb-6 flex flex-wrap items-center gap-2">
          <RangePicker value={days} onChange={setDays} />
          <Link to="/meals/new">
            <Button>Log a meal</Button>
          </Link>
        </div>
      </div>

      {timelineQuery.isPending && <Spinner label="Loading your diary" />}
      {timelineQuery.isError && <Alert>Could not load your diary. Please refresh.</Alert>}

      {timelineQuery.isSuccess && grouped.length === 0 && (
        <EmptyState title="Nothing recorded in this period yet">
          <p>
            Start with{' '}
            <Link to="/meals/new" className="font-medium text-accent-600 hover:underline">
              a meal
            </Link>{' '}
            or{' '}
            <Link to="/stool/new" className="font-medium text-accent-600 hover:underline">
              a bowel movement
            </Link>
            . A week of entries is usually enough for patterns to start showing.
          </p>
        </EmptyState>
      )}

      <div className="flex flex-col gap-4">
        {grouped.map(([key, events]) => (
          <Card key={key}>
            <h2 className="text-sm font-semibold text-ink-900 dark:text-ink-50">
              {formatDay(events[0]!.occurredAt)}
            </h2>
            <ul className="mt-1 divide-y divide-ink-100 dark:divide-ink-800">
              {events.map((event, index) => (
                <EventRow key={`${event.kind}-${event.occurredAt}-${index}`} event={event} />
              ))}
            </ul>
          </Card>
        ))}
      </div>
    </div>
  )
}
