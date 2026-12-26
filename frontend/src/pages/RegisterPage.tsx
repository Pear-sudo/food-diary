import { useState } from 'react'
import { Link, Navigate, useSearchParams } from 'react-router-dom'
import { useAuth } from '../auth/AuthProvider'
import { ApiError } from '../api/client'
import { useInviteRequired } from '../lib/useInviteRequired'
import { usePageTitle } from '../lib/usePageTitle'
import { Alert, Button, Card, Field, Input, PageHeader } from '../components/ui'

export function RegisterPage() {
  usePageTitle('Create account')
  const { user, register } = useAuth()
  const inviteRequired = useInviteRequired()
  const [searchParams] = useSearchParams()

  const [username, setUsername] = useState('')
  const [password, setPassword] = useState('')
  const [confirm, setConfirm] = useState('')
  // An invite can be shared as /register?invite=ABCD-EFGH, so the field starts
  // filled in when someone follows that link.
  const [inviteCode, setInviteCode] = useState(searchParams.get('invite') ?? '')
  const [error, setError] = useState<string | null>(null)
  const [fieldErrors, setFieldErrors] = useState<Record<string, string>>({})
  const [submitting, setSubmitting] = useState(false)
  const [justRegistered, setJustRegistered] = useState(false)

  // register() sets the user, which re-renders straight into this guard -- so the
  // guard, not a navigate() call, decides where a new account lands.
  if (user) {
    return <Navigate to={justRegistered ? '/meals/new' : '/timeline'} replace />
  }

  async function handleSubmit(event: React.FormEvent) {
    event.preventDefault()
    setError(null)
    setFieldErrors({})

    if (password !== confirm) {
      setFieldErrors({ confirm: 'The two passwords do not match.' })
      return
    }

    setSubmitting(true)
    try {
      setJustRegistered(true)
      await register(username, password, inviteCode)
    } catch (caught) {
      setJustRegistered(false)
      if (caught instanceof ApiError) {
        setFieldErrors(caught.fieldErrors)
        // A conflict or other single-message error has no field to attach itself to.
        if (Object.keys(caught.fieldErrors).length === 0) setError(caught.message)
      } else {
        setError('Could not reach the server. Please try again.')
      }
    } finally {
      setSubmitting(false)
    }
  }

  return (
    <div className="mx-auto max-w-md">
      <PageHeader
        title="Create your account"
        description={
          inviteRequired
            ? 'Sign-up is by invitation only. A username and password is all it takes besides the code — no email address is required.'
            : 'A username and password is all it takes — no email address is required.'
        }
      />
      <Card>
        <form onSubmit={handleSubmit} className="flex flex-col gap-4">
          {error && <Alert>{error}</Alert>}

          {inviteRequired && (
            <Field
              label="Invitation code"
              htmlFor="inviteCode"
              error={fieldErrors.inviteCode}
              hint="Dashes and capitalisation do not matter."
            >
              <Input
                id="inviteCode"
                name="inviteCode"
                required
                autoFocus
                autoComplete="off"
                autoCapitalize="characters"
                spellCheck={false}
                placeholder="ABCD-EFGH"
                className="font-mono tracking-wider uppercase"
                value={inviteCode}
                onChange={(event) => setInviteCode(event.target.value)}
              />
            </Field>
          )}

          <Field
            label="Username"
            htmlFor="username"
            error={fieldErrors.username}
            hint="3-32 characters. Letters, numbers, dots, underscores and hyphens."
          >
            <Input
              id="username"
              name="username"
              autoComplete="username"
              required
              value={username}
              onChange={(event) => setUsername(event.target.value)}
            />
          </Field>
          <Field
            label="Password"
            htmlFor="password"
            error={fieldErrors.password}
            hint="At least 8 characters."
          >
            <Input
              id="password"
              name="password"
              type="password"
              autoComplete="new-password"
              required
              value={password}
              onChange={(event) => setPassword(event.target.value)}
            />
          </Field>
          <Field label="Confirm password" htmlFor="confirm" error={fieldErrors.confirm}>
            <Input
              id="confirm"
              name="confirm"
              type="password"
              autoComplete="new-password"
              required
              value={confirm}
              onChange={(event) => setConfirm(event.target.value)}
            />
          </Field>
          <Button type="submit" disabled={submitting}>
            {submitting ? 'Creating account…' : 'Create account'}
          </Button>
        </form>
      </Card>
      <p className="mt-4 text-center text-sm text-ink-500 dark:text-ink-400">
        Already registered?{' '}
        <Link to="/login" className="font-medium text-accent-600 hover:underline dark:text-accent-300">
          Sign in
        </Link>
      </p>
    </div>
  )
}
