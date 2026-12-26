import { useState } from 'react'
import { Link, Navigate, useLocation, useNavigate } from 'react-router-dom'
import { useAuth } from '../auth/AuthProvider'
import { ApiError } from '../api/client'
import { useSiteConfig } from '../lib/useSiteConfig'
import { usePageTitle } from '../lib/usePageTitle'
import { TryDemo } from '../components/TryDemo'
import { Alert, Button, Card, Field, Input, PageHeader } from '../components/ui'

export function LoginPage() {
  usePageTitle('Sign in')
  const { user, login } = useAuth()
  const { demo } = useSiteConfig()
  const navigate = useNavigate()
  const location = useLocation()
  const [username, setUsername] = useState('')
  const [password, setPassword] = useState('')
  const [error, setError] = useState<string | null>(null)
  const [submitting, setSubmitting] = useState(false)

  const navigationState = location.state as { from?: string; expired?: boolean } | null
  const from = navigationState?.from ?? '/timeline'

  if (user) {
    return <Navigate to={from} replace />
  }

  async function handleSubmit(event: React.FormEvent) {
    event.preventDefault()
    setSubmitting(true)
    setError(null)
    try {
      await login(username, password)
      navigate(from, { replace: true })
    } catch (caught) {
      setError(
        caught instanceof ApiError
          ? caught.message
          : 'Could not reach the server. Please try again.',
      )
    } finally {
      setSubmitting(false)
    }
  }

  return (
    <div className="mx-auto max-w-md">
      <PageHeader title="Sign in" description="Pick up your diary where you left off." />
      <Card>
        <form onSubmit={handleSubmit} className="flex flex-col gap-4">
          {error && <Alert>{error}</Alert>}
          {!error && navigationState?.expired && (
            <Alert kind="success">Your session has ended. Please sign in again.</Alert>
          )}
          <Field label="Username" htmlFor="username">
            <Input
              id="username"
              name="username"
              autoComplete="username"
              autoFocus
              required
              value={username}
              onChange={(event) => setUsername(event.target.value)}
            />
          </Field>
          <Field label="Password" htmlFor="password">
            <Input
              id="password"
              name="password"
              type="password"
              autoComplete="current-password"
              required
              value={password}
              onChange={(event) => setPassword(event.target.value)}
            />
          </Field>
          <Button type="submit" disabled={submitting}>
            {submitting ? 'Signing in…' : 'Sign in'}
          </Button>
        </form>
      </Card>
      <p className="mt-4 text-center text-sm text-ink-500 dark:text-ink-400">
        No account yet?{' '}
        <Link to="/register" className="font-medium text-accent-600 hover:underline dark:text-accent-300">
          Create one
        </Link>
      </p>
      {demo && (
        <div className="mt-8 border-t border-ink-200 pt-6 dark:border-ink-800">
          <TryDemo />
        </div>
      )}
    </div>
  )
}
