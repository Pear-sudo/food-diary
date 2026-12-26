/**
 * Thin fetch wrapper. Every request sends credentials so the httpOnly session cookie
 * travels with it; there is no token in JavaScript to forget or leak.
 */

export class ApiError extends Error {
  readonly status: number
  /** Field-keyed validation messages, when the server supplied them. */
  readonly fieldErrors: Record<string, string>

  constructor(status: number, message: string, fieldErrors: Record<string, string> = {}) {
    super(message)
    this.name = 'ApiError'
    this.status = status
    this.fieldErrors = fieldErrors
  }
}

interface ProblemDetail {
  title?: string
  detail?: string
  errors?: Record<string, string>
}

async function toApiError(response: Response): Promise<ApiError> {
  let detail = response.statusText || 'Request failed'
  let fieldErrors: Record<string, string> = {}
  try {
    const body = (await response.json()) as ProblemDetail
    detail = body.detail ?? body.title ?? detail
    fieldErrors = body.errors ?? {}
  } catch {
    // A non-JSON error body (a proxy error page, say) leaves the status text in place.
  }
  return new ApiError(response.status, detail, fieldErrors)
}

type UnauthorizedHandler = () => void

let onUnauthorized: UnauthorizedHandler | null = null

/**
 * Registered once by the auth provider. A session can expire at any point, and
 * without this every query just fails with "could not load", leaving the user
 * staring at broken pages with no hint that they need to sign in again.
 */
export function setUnauthorizedHandler(handler: UnauthorizedHandler | null): void {
  onUnauthorized = handler
}

async function request<T>(path: string, init?: RequestInit): Promise<T> {
  const response = await fetch(path, {
    ...init,
    credentials: 'include',
    headers: {
      Accept: 'application/json',
      ...(init?.body ? { 'Content-Type': 'application/json' } : {}),
      ...init?.headers,
    },
  })

  if (!response.ok) {
    // The session probe is allowed to 401: that is simply "signed out".
    if (response.status === 401 && path !== '/api/auth/me') {
      onUnauthorized?.()
    }
    throw await toApiError(response)
  }
  if (response.status === 204) {
    return undefined as T
  }
  return (await response.json()) as T
}

export const api = {
  get: <T>(path: string) => request<T>(path),
  post: <T>(path: string, body?: unknown) =>
    request<T>(path, { method: 'POST', body: body === undefined ? undefined : JSON.stringify(body) }),
  put: <T>(path: string, body: unknown) =>
    request<T>(path, { method: 'PUT', body: JSON.stringify(body) }),
  patch: <T>(path: string, body: unknown) =>
    request<T>(path, { method: 'PATCH', body: JSON.stringify(body) }),
  delete: <T>(path: string) => request<T>(path, { method: 'DELETE' }),
}

/**
 * Fetches a file and hands it to the browser as a download.
 *
 * Navigating the page at the URL instead would replace the app with whatever came
 * back -- including a raw JSON error page if the session had expired mid-visit.
 */
export async function downloadFile(path: string, fallbackName: string): Promise<void> {
  const response = await fetch(path, { credentials: 'include' })
  if (!response.ok) {
    if (response.status === 401) onUnauthorized?.()
    throw await toApiError(response)
  }

  // Prefer the filename the server chose, so exports keep their date range.
  const disposition = response.headers.get('Content-Disposition') ?? ''
  const match = /filename="?([^"]+)"?/.exec(disposition)
  const filename = match?.[1] ?? fallbackName

  const blob = await response.blob()
  const url = URL.createObjectURL(blob)
  try {
    const link = document.createElement('a')
    link.href = url
    link.download = filename
    document.body.appendChild(link)
    link.click()
    link.remove()
  } finally {
    // Revoking immediately can cancel the download in some browsers.
    window.setTimeout(() => URL.revokeObjectURL(url), 10_000)
  }
}

/** Builds a query string, dropping keys whose value is undefined or empty. */
export function queryString(params: Record<string, string | number | undefined>): string {
  const search = new URLSearchParams()
  for (const [key, value] of Object.entries(params)) {
    if (value !== undefined && value !== '') {
      search.set(key, String(value))
    }
  }
  const rendered = search.toString()
  return rendered ? `?${rendered}` : ''
}
