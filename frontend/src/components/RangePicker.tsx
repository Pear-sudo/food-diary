import { cx } from './ui'

export interface RangeOption {
  label: string
  days: number
}

/** `days: 0` means everything. */
export const rangeOptions: RangeOption[] = [
  { label: '7 days', days: 7 },
  { label: '30 days', days: 30 },
  { label: '90 days', days: 90 },
  { label: '1 year', days: 365 },
  { label: 'All', days: 0 },
]

export function RangePicker({
  value,
  onChange,
}: {
  value: number
  onChange: (days: number) => void
}) {
  return (
    <div className="inline-flex rounded-lg border border-ink-200 p-0.5 dark:border-ink-700" role="group" aria-label="Date range">
      {rangeOptions.map((option) => (
        <button
          key={option.days}
          type="button"
          onClick={() => onChange(option.days)}
          aria-pressed={value === option.days}
          className={cx(
            'rounded-md px-3 py-1.5 text-xs font-medium transition-colors',
            value === option.days
              ? 'bg-accent-600 text-white'
              : 'text-ink-600 hover:bg-ink-100 dark:text-ink-300 dark:hover:bg-ink-800',
          )}
        >
          {option.label}
        </button>
      ))}
    </div>
  )
}
