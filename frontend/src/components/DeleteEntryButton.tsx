import { useState } from 'react'
import { Button } from './ui'

/**
 * Two-step delete. Entries are the point of the diary, so removing one asks first
 * rather than relying on an undo that does not exist.
 */
export function DeleteEntryButton({
  label,
  onConfirm,
  pending = false,
}: {
  label: string
  onConfirm: () => void
  pending?: boolean
}) {
  const [confirming, setConfirming] = useState(false)

  if (!confirming) {
    return (
      <Button type="button" variant="danger" onClick={() => setConfirming(true)}>
        Delete
      </Button>
    )
  }

  return (
    <span className="flex flex-wrap items-center gap-2">
      <span className="text-xs text-band-loose">Delete this {label}?</span>
      <Button type="button" variant="secondary" onClick={onConfirm} disabled={pending}>
        {pending ? 'Deleting…' : 'Yes, delete'}
      </Button>
      <Button type="button" variant="ghost" onClick={() => setConfirming(false)}>
        Keep
      </Button>
    </span>
  )
}
