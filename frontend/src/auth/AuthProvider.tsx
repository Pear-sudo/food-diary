import { createContext, useCallback, useContext, useEffect, useMemo, useState } from 'react'
import type { ReactNode } from 'react'
import { useQueryClient } from '@tanstack/react-query'
import { authApi } from '../api/endpoints'
import { ApiError, setUnauthorizedHandler } from '../api/client'
import type { User } from '../api/types'

interface AuthContextValue {
  user: User | null
  /** True only until the initial "who am I" check settles, so routes don't flash. */
  initialising: boolean
  /** True after signing out on purpose, as opposed to a session that ran out. */
  signedOut: boolean
  login: (username: string, password: string) => Promise<void>
  register: (username: string, password: string, inviteCode: string) => Promise<void>
  startDemo: () => Promise<void>
  logout: () => Promise<void>
}

const AuthContext = createContext<AuthContextValue | null>(null)

export function AuthProvider({ children }: { children: ReactNode }) {
  const [user, setUser] = useState<User | null>(null)
  const [initialising, setInitialising] = useState(true)
  const [signedOut, setSignedOut] = useState(false)
  const queryClient = useQueryClient()

  // The session lives in an httpOnly cookie that JavaScript cannot read, so the only
  // way to know whether we are signed in is to ask the server once on start-up.
  useEffect(() => {
    let cancelled = false
    authApi
      .me()
      .then((me) => {
        if (!cancelled) setUser(me)
      })
      .catch((error: unknown) => {
        // A 401 here is the normal signed-out case, not a failure worth surfacing.
        if (!cancelled && !(error instanceof ApiError && error.status === 401)) {
          console.error('Failed to restore session', error)
        }
      })
      .finally(() => {
        if (!cancelled) setInitialising(false)
      })
    return () => {
      cancelled = true
    }
  }, [])

  // A session can lapse while the app is open. Without this every query just fails
  // with a generic error and the user is left on pages that will never load.
  useEffect(() => {
    setUnauthorizedHandler(() => {
      setUser((current) => {
        if (current === null) return current
        queryClient.clear()
        return null
      })
    })
    return () => setUnauthorizedHandler(null)
  }, [queryClient])

  useEffect(() => {
    if (user) setSignedOut(false)
  }, [user])

  const login = useCallback(
    async (username: string, password: string) => {
      setUser(await authApi.login(username, password))
      await queryClient.invalidateQueries()
    },
    [queryClient],
  )

  const register = useCallback(
    async (username: string, password: string, inviteCode: string) => {
      setUser(await authApi.register(username, password, inviteCode))
      await queryClient.invalidateQueries()
    },
    [queryClient],
  )

  const startDemo = useCallback(async () => {
    setUser(await authApi.startDemo(Intl.DateTimeFormat().resolvedOptions().timeZone))
    await queryClient.invalidateQueries()
  }, [queryClient])

  const logout = useCallback(async () => {
    await authApi.logout()
    setSignedOut(true)
    setUser(null)
    // Drop every cached query so the next account cannot see the previous one's data.
    queryClient.clear()
  }, [queryClient])

  const value = useMemo<AuthContextValue>(
    () => ({ user, initialising, signedOut: signedOut && !user, login, register, startDemo, logout }),
    [user, initialising, signedOut, login, register, startDemo, logout],
  )

  return <AuthContext.Provider value={value}>{children}</AuthContext.Provider>
}

export function useAuth(): AuthContextValue {
  const context = useContext(AuthContext)
  if (!context) {
    throw new Error('useAuth must be used inside an AuthProvider')
  }
  return context
}
