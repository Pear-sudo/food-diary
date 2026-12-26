import type { BristolBand, BristolTypeInfo } from '../api/types'
import { cx } from './ui'

/**
 * Abstract, deliberately unglamorous illustrations of each Bristol type. They exist
 * because "type 4" is much easier to pick correctly with a shape to compare against,
 * which is the whole point of a standardised scale.
 */
function BristolGlyph({ type }: { type: number }) {
  const common = { fill: 'currentColor' } as const
  switch (type) {
    case 1:
      return (
        <svg viewBox="0 0 64 24" className="h-6 w-16" aria-hidden>
          {[8, 22, 36, 50].map((x) => (
            <circle key={x} cx={x} cy="12" r="5" {...common} />
          ))}
        </svg>
      )
    case 2:
      // A lumpy sausage: overlapping circles with gaps between them, so the outline
      // reads as bumpy rather than as the smooth bar of type 4.
      return (
        <svg viewBox="0 0 64 24" className="h-6 w-16" aria-hidden>
          <rect x="8" y="9" width="48" height="6" rx="3" {...common} />
          {[12, 24, 36, 48].map((x) => (
            <circle key={x} cx={x} cy="12" r="6" {...common} />
          ))}
        </svg>
      )
    case 3:
      // Cracked: drawn as separate segments with real gaps rather than painting
      // cracks in the background colour, which would disappear on a dark card.
      return (
        <svg viewBox="0 0 64 24" className="h-6 w-16" aria-hidden>
          {[4, 19, 34, 49].map((x) => (
            <rect key={x} x={x} y="7" width="13" height="10" rx="2" {...common} />
          ))}
        </svg>
      )
    case 4:
      return (
        <svg viewBox="0 0 64 24" className="h-6 w-16" aria-hidden>
          <rect x="4" y="7" width="56" height="10" rx="5" {...common} />
        </svg>
      )
    case 5:
      return (
        <svg viewBox="0 0 64 24" className="h-6 w-16" aria-hidden>
          {[12, 32, 52].map((x) => (
            <ellipse key={x} cx={x} cy="12" rx="9" ry="6" {...common} />
          ))}
        </svg>
      )
    case 6:
      return (
        <svg viewBox="0 0 64 24" className="h-6 w-16" aria-hidden>
          <path
            d="M6 14c3-6 8 2 12-3s7 6 11 1 8 4 12-1 7 3 13-1v7H6z"
            {...common}
          />
        </svg>
      )
    default:
      return (
        <svg viewBox="0 0 64 24" className="h-6 w-16" aria-hidden>
          <path d="M4 16c6 0 6-4 12-4s6 4 12 4 6-4 12-4 6 4 12 4v3H4z" {...common} />
          <rect x="4" y="18" width="56" height="3" rx="1.5" {...common} />
        </svg>
      )
  }
}

const bandStyles: Record<BristolBand, { ring: string; text: string; label: string }> = {
  CONSTIPATED: {
    ring: 'border-band-constipated bg-band-constipated/10',
    text: 'text-band-constipated',
    label: 'Constipation',
  },
  NORMAL: {
    ring: 'border-band-normal bg-band-normal/10',
    text: 'text-band-normal',
    label: 'Normal',
  },
  LOOSE: {
    ring: 'border-band-loose bg-band-loose/10',
    text: 'text-band-loose',
    label: 'Loose',
  },
}

interface Props {
  scale: BristolTypeInfo[]
  /** The chosen types, in the order they were picked. */
  value: number[]
  onChange: (types: number[]) => void
}

const MAX_TYPES = 2

/** Tapping a chosen type removes it; a third choice replaces the earlier of the two. */
function toggle(chosen: number[], type: number): number[] {
  return chosen.includes(type)
    ? chosen.filter((other) => other !== type)
    : [...chosen, type].slice(-MAX_TYPES)
}

export function BristolSelector({ scale, value, onChange }: Props) {
  return (
    <fieldset>
      <legend className="sr-only">Bristol stool type</legend>
      <div className="grid gap-2 sm:grid-cols-2">
        {scale.map((info) => {
          const band = bandStyles[info.band]
          const selected = value.includes(info.type)
          return (
            <button
              key={info.type}
              type="button"
              onClick={() => onChange(toggle(value, info.type))}
              aria-pressed={selected}
              className={cx(
                'flex items-start gap-3 rounded-xl border p-3 text-left transition-colors',
                selected
                  ? band.ring
                  : 'border-ink-200 hover:border-ink-300 hover:bg-ink-100/60 dark:border-ink-700 dark:hover:bg-ink-800',
              )}
            >
              <span className={cx('mt-0.5 shrink-0', selected ? band.text : 'text-ink-400')}>
                <BristolGlyph type={info.type} />
              </span>
              <span className="min-w-0">
                <span className="flex items-center gap-2">
                  <span className="text-sm font-semibold text-ink-900 dark:text-ink-50">
                    Type {info.type}
                  </span>
                  <span className={cx('text-[10px] font-semibold uppercase tracking-wide', band.text)}>
                    {band.label}
                  </span>
                </span>
                <span className="block text-sm text-ink-700 dark:text-ink-200">{info.label}</span>
                <span className="block text-xs text-ink-500 dark:text-ink-400">
                  {info.description}
                </span>
              </span>
            </button>
          )
        })}
      </div>
    </fieldset>
  )
}

export function BandPill({ band }: { band: BristolBand }) {
  const style = bandStyles[band]
  return (
    <span
      className={cx(
        'rounded-full border px-2 py-0.5 text-[10px] font-semibold uppercase tracking-wide',
        style.ring,
        style.text,
      )}
    >
      {style.label}
    </span>
  )
}
