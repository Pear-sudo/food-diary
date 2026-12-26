import { useEffect, useId, useMemo, useRef, useState } from 'react'
import { ingredientApi } from '../api/endpoints'
import type { Ingredient } from '../api/types'
import { cleanIngredientName, normalizeIngredient } from '../lib/normalizeIngredient'
import { cx } from './ui'

export interface SelectedIngredient {
  /** Server id. Ingredients are created the moment they are added, never on meal save. */
  id: string
  /** As the user will see it. */
  name: string
  /** Dedupe key; matches the server's normalisation. */
  normalized: string
  quantityNote?: string
  /** True when adding it also created it, purely so the UI can say so. */
  isNew: boolean
}

interface Props {
  value: SelectedIngredient[]
  onChange: (next: SelectedIngredient[]) => void
  id?: string
  /** Fired after a brand-new ingredient is persisted, so callers can refresh caches. */
  onIngredientCreated?: () => void
}

const DEBOUNCE_MS = 200

export function IngredientCombobox({ value, onChange, id, onIngredientCreated }: Props) {
  const [query, setQuery] = useState('')
  const [suggestions, setSuggestions] = useState<Ingredient[]>([])
  const [open, setOpen] = useState(false)
  const [highlighted, setHighlighted] = useState(0)
  const [duplicateWarning, setDuplicateWarning] = useState<string | null>(null)
  const [saving, setSaving] = useState(false)
  const [saveError, setSaveError] = useState<string | null>(null)
  const inputRef = useRef<HTMLInputElement>(null)
  const generatedId = useId()
  const inputId = id ?? generatedId
  const listboxId = `${inputId}-listbox`
  const optionId = (index: number) => `${inputId}-option-${index}`

  const selectedKeys = useMemo(
    () => new Set(value.map((item) => item.normalized)),
    [value],
  )

  // Debounced lookup. A stale response from a slower earlier keystroke is discarded
  // so the list always reflects what is currently in the box.
  useEffect(() => {
    let cancelled = false
    const handle = window.setTimeout(() => {
      ingredientApi
        .autocomplete(query)
        .then((results) => {
          if (!cancelled) setSuggestions(results)
        })
        .catch(() => {
          if (!cancelled) setSuggestions([])
        })
    }, DEBOUNCE_MS)

    return () => {
      cancelled = true
      window.clearTimeout(handle)
    }
  }, [query])

  // Already-chosen ingredients are filtered out rather than shown and rejected.
  const visibleSuggestions = useMemo(
    () => suggestions.filter((item) => !selectedKeys.has(item.normalizedName)),
    [suggestions, selectedKeys],
  )

  const trimmedQuery = query.trim()
  const normalizedQuery = normalizeIngredient(query)
  const exactExists = visibleSuggestions.some((item) => item.normalizedName === normalizedQuery)
  const canCreate = normalizedQuery.length > 0 && !exactExists

  useEffect(() => {
    setHighlighted(0)
  }, [query, suggestions.length])

  /**
   * Adds an ingredient to the meal. A name that does not exist yet is created on the
   * server first: the vocabulary is its own concern, so a typo corrected here -- or an
   * ingredient added and then abandoned -- is kept even if this meal is never saved.
   */
  async function add(rawName: string, existing?: Ingredient) {
    const normalized = normalizeIngredient(rawName)
    if (!normalized) return

    if (selectedKeys.has(normalized)) {
      // Same ingredient under a different spelling: say so instead of silently ignoring.
      setDuplicateWarning(`"${cleanIngredientName(rawName)}" is already on this meal.`)
      setQuery('')
      return
    }

    setDuplicateWarning(null)
    setSaveError(null)

    if (existing) {
      onChange([
        ...value,
        { id: existing.id, name: existing.name, normalized: existing.normalizedName, isNew: false },
      ])
      setQuery('')
      setOpen(false)
      inputRef.current?.focus()
      return
    }

    setSaving(true)
    try {
      const created = await ingredientApi.create(cleanIngredientName(rawName))
      onChange([
        ...value,
        { id: created.id, name: created.name, normalized: created.normalizedName, isNew: true },
      ])
      setQuery('')
      setOpen(false)
      onIngredientCreated?.()
    } catch {
      setSaveError('Could not save that ingredient. Please try again.')
    } finally {
      setSaving(false)
      inputRef.current?.focus()
    }
  }

  function remove(normalized: string) {
    setDuplicateWarning(null)
    onChange(value.filter((item) => item.normalized !== normalized))
  }

  function setQuantity(normalized: string, quantityNote: string) {
    onChange(
      value.map((item) => (item.normalized === normalized ? { ...item, quantityNote } : item)),
    )
  }

  const optionCount = visibleSuggestions.length + (canCreate ? 1 : 0)

  function handleKeyDown(event: React.KeyboardEvent<HTMLInputElement>) {
    if (event.key === 'ArrowDown') {
      event.preventDefault()
      setOpen(true)
      setHighlighted((current) => (optionCount === 0 ? 0 : (current + 1) % optionCount))
      return
    }
    if (event.key === 'ArrowUp') {
      event.preventDefault()
      setHighlighted((current) => (optionCount === 0 ? 0 : (current - 1 + optionCount) % optionCount))
      return
    }
    if (event.key === 'Enter') {
      // Enter belongs to the combobox while there is something to commit; letting it
      // through would submit the meal form with a half-typed ingredient.
      if (trimmedQuery.length === 0) return
      event.preventDefault()
      const picked = visibleSuggestions[highlighted]
      if (picked) {
        void add(picked.name, picked)
      } else if (canCreate) {
        void add(trimmedQuery)
      }
      return
    }
    if (event.key === 'Escape') {
      setOpen(false)
      return
    }
    if (event.key === 'Backspace' && query.length === 0 && value.length > 0) {
      // Backspace on an empty box removes the last chip, as in a mail "To:" field.
      const last = value[value.length - 1]
      if (last) remove(last.normalized)
    }
  }

  return (
    <div className="flex flex-col gap-2">
      {value.length > 0 && (
        <ul className="flex flex-col gap-2">
          {value.map((item) => (
            <li
              key={item.id}
              className="flex items-center gap-2 rounded-lg border border-ink-200 bg-ink-50 px-3 py-2 dark:border-ink-700 dark:bg-ink-800/60"
            >
              <span className="flex-1 truncate text-sm font-medium text-ink-800 dark:text-ink-100">
                {item.name}
                {item.isNew && (
                  <span className="ml-2 rounded-full bg-accent-100 px-2 py-0.5 text-[10px] font-semibold uppercase tracking-wide text-accent-700 dark:bg-accent-700/30 dark:text-accent-300">
                    new
                  </span>
                )}
              </span>
              <input
                aria-label={`Quantity for ${item.name}`}
                placeholder="amount (optional)"
                value={item.quantityNote ?? ''}
                onChange={(event) => setQuantity(item.normalized, event.target.value)}
                className="w-36 rounded-md border border-ink-200 bg-white px-2 py-1 text-xs text-ink-700 placeholder:text-ink-400 focus:border-accent-500 focus:outline-none dark:border-ink-700 dark:bg-ink-900 dark:text-ink-200"
              />
              <button
                type="button"
                onClick={() => remove(item.normalized)}
                aria-label={`Remove ${item.name}`}
                className="rounded-md px-2 py-1 text-sm text-ink-500 transition-colors hover:bg-ink-200 hover:text-ink-800 dark:hover:bg-ink-700 dark:hover:text-ink-100"
              >
                ×
              </button>
            </li>
          ))}
        </ul>
      )}

      <div className="relative">
        <input
          ref={inputRef}
          id={inputId}
          role="combobox"
          aria-expanded={open}
          aria-controls={listboxId}
          aria-autocomplete="list"
          // Without this a screen reader announces the box but never which suggestion
          // the arrow keys have landed on.
          aria-activedescendant={open && optionCount > 0 ? optionId(highlighted) : undefined}
          autoComplete="off"
          placeholder={value.length === 0 ? 'Start typing an ingredient…' : 'Add another ingredient…'}
          value={query}
          onChange={(event) => {
            setQuery(event.target.value)
            setOpen(true)
            setDuplicateWarning(null)
          }}
          onFocus={() => setOpen(true)}
          onBlur={() => window.setTimeout(() => setOpen(false), 120)}
          onKeyDown={handleKeyDown}
          disabled={saving}
          className="w-full rounded-lg border border-ink-300 bg-white px-3 py-2 text-sm text-ink-900 placeholder:text-ink-400 focus:border-accent-500 focus:outline-none focus:ring-2 focus:ring-accent-500/30 dark:border-ink-700 dark:bg-ink-900 dark:text-ink-100"
        />

        {open && (visibleSuggestions.length > 0 || canCreate) && (
          <ul
            id={listboxId}
            role="listbox"
            className="absolute z-20 mt-1 max-h-64 w-full overflow-auto rounded-lg border border-ink-200 bg-white py-1 shadow-lg dark:border-ink-700 dark:bg-ink-900"
          >
            {visibleSuggestions.map((item, index) => (
              // role="presentation": the option role belongs to the focusable element,
              // and an intervening listitem would break the listbox structure.
              <li key={item.id} role="presentation">
                <button
                  type="button"
                  id={optionId(index)}
                  role="option"
                  aria-selected={index === highlighted}
                  onMouseDown={(event) => event.preventDefault()}
                  onMouseEnter={() => setHighlighted(index)}
                  onClick={() => void add(item.name, item)}
                  className={cx(
                    'flex w-full items-center justify-between px-3 py-2 text-left text-sm',
                    index === highlighted
                      ? 'bg-accent-50 text-accent-700 dark:bg-accent-700/25 dark:text-accent-100'
                      : 'text-ink-700 dark:text-ink-200',
                  )}
                >
                  <span>{item.name}</span>
                  <span className="text-xs text-ink-400">logged before</span>
                </button>
              </li>
            ))}

            {canCreate && (
              <li role="presentation">
                <button
                  type="button"
                  id={optionId(visibleSuggestions.length)}
                  role="option"
                  aria-selected={highlighted === visibleSuggestions.length}
                  onMouseDown={(event) => event.preventDefault()}
                  onMouseEnter={() => setHighlighted(visibleSuggestions.length)}
                  onClick={() => void add(trimmedQuery)}
                  className={cx(
                    'flex w-full items-center justify-between px-3 py-2 text-left text-sm',
                    highlighted === visibleSuggestions.length
                      ? 'bg-accent-50 text-accent-700 dark:bg-accent-700/25 dark:text-accent-100'
                      : 'text-ink-700 dark:text-ink-200',
                  )}
                >
                  <span>
                    Add “<strong>{cleanIngredientName(trimmedQuery)}</strong>”
                  </span>
                  <span className="text-xs text-ink-400">new ingredient</span>
                </button>
              </li>
            )}
          </ul>
        )}
      </div>

      {saveError ? (
        <p role="alert" className="text-xs font-medium text-band-loose">
          {saveError}
        </p>
      ) : duplicateWarning ? (
        <p role="alert" className="text-xs font-medium text-band-constipated">
          {duplicateWarning}
        </p>
      ) : (
        <p className="text-xs text-ink-500 dark:text-ink-400">
          Suggestions come from ingredients you have logged before. Press Enter to add —
          new ingredients are saved straight away, whether or not you save this meal.
        </p>
      )}
    </div>
  )
}
