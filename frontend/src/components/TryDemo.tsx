import { useState } from 'react'
import { useAuth } from '../auth/AuthProvider'
import { ApiError } from '../api/client'
import { Alert, Button } from './ui'

/** Opens a diary with sample data in one click. Show it only where the server offers a demo. */
export function TryDemo() {
  const { startDemo } = useAuth()
  const [error, setError] = useState<string | null>(null)
  const [starting, setStarting] = useState(false)

  async function handleClick() {
    setStarting(true)
    setError(null)
    try {
      await startDemo()
    } catch (caught) {
      setError(
        caught instanceof ApiError
          ? caught.message
          : 'Could not reach the server. Please try again.',
      )
      setStarting(false)
    }
  }

  return (
    <div className="flex flex-col items-start gap-3">
      {error && <Alert>{error}</Alert>}
      <Button onClick={handleClick} disabled={starting}>
        {starting ? 'Opening the demo…' : 'Try the demo'}
      </Button>
      <p className="text-sm text-ink-500 dark:text-ink-400">
        No account needed. You get your own diary with sample data, deleted after 24 hours.
      </p>
    </div>
  )
}
