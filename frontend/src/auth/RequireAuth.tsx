import type { ReactNode } from 'react'
import { Navigate, useLocation } from 'react-router-dom'
import { useAuth } from './AuthProvider'
import { Spinner } from '../components/ui'

/** Gate for the diary routes. Sends signed-out visitors to the login page. */
export function RequireAuth({ children }: { children: ReactNode }) {
  const { user, initialising, signedOut } = useAuth()
  const location = useLocation()

  if (initialising) {
    return (
      <div className="flex justify-center py-24">
        <Spinner label="Checking your session" />
      </div>
    )
  }

  if (signedOut) return <Navigate to="/" replace />

  if (!user) {
    // Remembering where they were headed lets login send them straight back.
    return (
      <Navigate
        to="/login"
        replace
        state={{ from: `${location.pathname}${location.search}`, expired: true }}
      />
    )
  }

  return <>{children}</>
}
