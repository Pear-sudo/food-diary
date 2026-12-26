import { useMemo } from 'react'
import { useRangeParam } from '../lib/useRangeParam'
import { useQuery } from '@tanstack/react-query'
import { diaryApi } from '../api/endpoints'
import type { BristolDistributionBucket, IngredientCorrelation } from '../api/types'
import { RangePicker } from '../components/RangePicker'
import { rangeStart } from '../lib/datetime'
import { usePageTitle } from '../lib/usePageTitle'
import { Alert, Card, EmptyState, PageHeader, Spinner, cx } from '../components/ui'

function bandForType(type: number): 'CONSTIPATED' | 'NORMAL' | 'LOOSE' {
  if (type <= 2) return 'CONSTIPATED'
  if (type <= 4) return 'NORMAL'
  return 'LOOSE'
}

const barColour: Record<string, string> = {
  CONSTIPATED: 'bg-band-constipated',
  NORMAL: 'bg-band-normal',
  LOOSE: 'bg-band-loose',
}

function DistributionChart({
  buckets,
  entries,
}: {
  buckets: BristolDistributionBucket[]
  entries: number
}) {
  const max = Math.max(1, ...buckets.map((bucket) => bucket.count))
  const counted = buckets.reduce((sum, bucket) => sum + bucket.count, 0)

  return (
    <div>
      <div className="flex items-end gap-2" role="img" aria-label="Distribution of Bristol types">
        {buckets.map((bucket) => (
          <div key={bucket.bristolType} className="flex flex-1 flex-col items-center gap-1.5">
            <span className="text-xs tabular-nums text-ink-500 dark:text-ink-400">
              {bucket.count}
            </span>
            <div
              className={cx(
                'w-full rounded-t-md transition-all',
                barColour[bandForType(bucket.bristolType)],
                bucket.count === 0 && 'opacity-25',
              )}
              style={{ height: `${Math.max(4, (bucket.count / max) * 120)}px` }}
            />
            <span className="text-xs font-medium text-ink-700 dark:text-ink-200">
              {bucket.bristolType}
            </span>
          </div>
        ))}
      </div>
      <p className="mt-3 text-xs text-ink-500 dark:text-ink-400">
        {entries} {entries === 1 ? 'entry' : 'entries'}
        {counted > entries && ', with those of two types counted under both'}. Types 3 and 4 are considered normal; the
        further from the middle, the more constipated (left) or loose (right).
      </p>
    </div>
  )
}

function CorrelationTable({ rows }: { rows: IngredientCorrelation[] }) {
  return (
    <div className="overflow-x-auto">
      <table className="w-full text-left text-sm">
        <thead>
          <tr className="border-b border-ink-200 text-xs uppercase tracking-wide text-ink-500 dark:border-ink-700 dark:text-ink-400">
            <th scope="col" className="py-2 pr-4 font-medium">Ingredient</th>
            <th scope="col" className="py-2 pr-4 font-medium">Meals</th>
            <th scope="col" className="py-2 pr-4 font-medium">Followed by a bad entry</th>
            <th scope="col" className="py-2 font-medium">Compared with average</th>
          </tr>
        </thead>
        <tbody className="divide-y divide-ink-100 dark:divide-ink-800">
          {rows.map((row) => {
            // With no abnormal entries at all the baseline is zero and the ratio is
            // undefined; showing "0.00x" reads as "never a problem", the opposite.
            const comparable = row.baselineRatePercent > 0
            const elevated = comparable && row.lift > 1.2
            return (
              <tr key={row.ingredientName}>
                <td className="py-2.5 pr-4 font-medium text-ink-900 dark:text-ink-50">
                  {row.ingredientName}
                </td>
                <td className="py-2.5 pr-4 tabular-nums text-ink-600 dark:text-ink-300">
                  {row.mealCount}
                </td>
                <td className="py-2.5 pr-4 tabular-nums text-ink-600 dark:text-ink-300">
                  {row.followedByAbnormal} of {row.mealCount} ({row.ratePercent}%)
                </td>
                <td className="py-2.5">
                  <span
                    className={cx(
                      'rounded-full px-2 py-0.5 text-xs font-semibold tabular-nums',
                      elevated
                        ? 'bg-band-loose/15 text-band-loose'
                        : 'bg-ink-100 text-ink-500 dark:bg-ink-800 dark:text-ink-400',
                    )}
                  >
                    {comparable ? `${row.lift.toFixed(2)}×` : 'n/a'}
                  </span>
                </td>
              </tr>
            )
          })}
        </tbody>
      </table>
    </div>
  )
}

export function InsightsPage() {
  usePageTitle('Insights')
  const [days, setDays] = useRangeParam('insights', 90)
  const from = useMemo(() => rangeStart(days), [days])

  const insightsQuery = useQuery({
    queryKey: ['insights', days],
    queryFn: () => diaryApi.insights({ from }),
  })

  const insights = insightsQuery.data

  return (
    <div>
      <div className="mb-6 flex flex-wrap items-end justify-between gap-4">
        <PageHeader
          title="Insights"
          description="Which ingredients tend to show up before a difficult day — and how your entries are distributed across the Bristol scale."
        />
        <div className="mb-6">
          <RangePicker value={days} onChange={setDays} />
        </div>
      </div>

      {insightsQuery.isPending && <Spinner label="Crunching your diary" />}
      {insightsQuery.isError && <Alert>Could not load insights. Please refresh.</Alert>}

      {insights && (
        <div className="flex flex-col gap-4">
          <Card className="border-accent-300/50 bg-accent-50/40 dark:bg-accent-700/10">
            <h2 className="text-sm font-semibold text-ink-900 dark:text-ink-50">
              How to read this
            </h2>
            <p className="mt-1.5 text-sm leading-relaxed text-ink-600 dark:text-ink-300">
              For every ingredient you have eaten at least {insights.minimumMealsForInclusion}{' '}
              times, this counts how often a meal containing it was followed, between{' '}
              {insights.windowFromHours} and {insights.windowToHours} hours later, by a stool
              entry with a type outside the normal 3-4. Across all your meals that happened{' '}
              {insights.baselineRatePercent}% of the time, and the last column compares each
              ingredient with that average.
            </p>
            <p className="mt-2 text-sm font-medium leading-relaxed text-ink-700 dark:text-ink-200">
              This is a correlation in a small personal sample, not a cause, and not medical
              advice. Common ingredients you eat daily will appear alongside genuine triggers.
              Use it to decide what to discuss with your doctor or what to try eliminating
              under their guidance.
            </p>
          </Card>

          <div className="grid gap-4 lg:grid-cols-5">
            <Card className="lg:col-span-3">
              <h2 className="mb-4 text-sm font-semibold text-ink-900 dark:text-ink-50">
                Ingredients by association
              </h2>
              {insights.correlations.length === 0 ? (
                <EmptyState title="Not enough data yet">
                  <p>
                    Ingredients appear here once you have logged them in at least{' '}
                    {insights.minimumMealsForInclusion} meals alongside some stool entries.
                    So far this period covers {insights.mealsAnalysed} meals and{' '}
                    {insights.stoolEntriesAnalysed} entries.
                  </p>
                </EmptyState>
              ) : (
                <CorrelationTable rows={insights.correlations} />
              )}
            </Card>

            <Card className="lg:col-span-2">
              <h2 className="mb-4 text-sm font-semibold text-ink-900 dark:text-ink-50">
                Bristol type distribution
              </h2>
              <DistributionChart
                buckets={insights.bristolDistribution}
                entries={insights.stoolEntriesAnalysed}
              />
            </Card>
          </div>
        </div>
      )}
    </div>
  )
}
