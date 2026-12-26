import { render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { MemoryRouter, Route, Routes } from 'react-router-dom'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { HomePage } from '../HomePage'
import { Layout } from '../../components/Layout'
import { RequireAuth } from '../../auth/RequireAuth'
import { AuthProvider } from '../../auth/AuthProvider'
import { ApiError } from '../../api/client'
import { authApi } from '../../api/endpoints'

vi.mock('../../api/endpoints', () => ({
  authApi: { config: vi.fn(), me: vi.fn(), startDemo: vi.fn(), logout: vi.fn() },
}))

const config = vi.mocked(authApi.config)
const startDemo = vi.mocked(authApi.startDemo)

function renderHome() {
  const queryClient = new QueryClient({ defaultOptions: { queries: { retry: false } } })
  return render(
    <QueryClientProvider client={queryClient}>
      <MemoryRouter>
        <AuthProvider>
          <Layout>
            <Routes>
              <Route path="/" element={<HomePage />} />
              <Route
                path="/timeline"
                element={
                  <RequireAuth>
                    <p>The timeline</p>
                  </RequireAuth>
                }
              />
              <Route path="/login" element={<p>The sign-in page</p>} />
            </Routes>
          </Layout>
        </AuthProvider>
      </MemoryRouter>
    </QueryClientProvider>,
  )
}

describe('the demo on the home page', () => {
  beforeEach(() => {
    config.mockReset()
    startDemo.mockReset()
    vi.mocked(authApi.me).mockRejectedValue(new ApiError(401, 'Unauthorized'))
  })

  it('is not offered unless the server has it', async () => {
    config.mockResolvedValue({ inviteRequired: false, demo: false })
    renderHome()
    await vi.waitFor(() => expect(screen.queryByText(/invitation only/)).toBeNull())
    expect(screen.queryByRole('button', { name: 'Try the demo' })).toBeNull()
  })

  it('opens with one click and says that it will be deleted', async () => {
    config.mockResolvedValue({ inviteRequired: true, demo: true })
    const demoEndsAt = '2027-01-02T12:00:00Z'
    startDemo.mockResolvedValue({ id: '1', username: 'demo-abc', demoEndsAt })
    renderHome()
    await userEvent.click(await screen.findByRole('button', { name: 'Try the demo' }))
    expect(await screen.findByText('The timeline')).toBeInTheDocument()
    expect(screen.getByRole('note')).toHaveTextContent(/don.t enter real health data/)

    vi.mocked(authApi.logout).mockResolvedValue()
    await userEvent.click(screen.getByRole('button', { name: 'Leave demo' }))
    expect(await screen.findByRole('button', { name: 'Try the demo' })).toBeInTheDocument()
    expect(screen.queryByText('The sign-in page')).toBeNull()
  })

  it('shows why the server refused', async () => {
    config.mockResolvedValue({ inviteRequired: true, demo: true })
    startDemo.mockRejectedValue(new ApiError(429, 'You have started many demos today.'))
    renderHome()
    await userEvent.click(await screen.findByRole('button', { name: 'Try the demo' }))
    expect(await screen.findByText('You have started many demos today.')).toBeInTheDocument()
  })
})
