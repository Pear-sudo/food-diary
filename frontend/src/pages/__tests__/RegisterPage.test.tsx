import { render, screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { MemoryRouter, Route, Routes } from 'react-router-dom'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { RegisterPage } from '../RegisterPage'
import { AuthProvider } from '../../auth/AuthProvider'
import { ApiError } from '../../api/client'
import { authApi } from '../../api/endpoints'

vi.mock('../../api/endpoints', () => ({
  authApi: { config: vi.fn(), me: vi.fn(), register: vi.fn(), login: vi.fn(), logout: vi.fn() },
}))

const config = vi.mocked(authApi.config)
const me = vi.mocked(authApi.me)
const register = vi.mocked(authApi.register)

function renderAt(path: string) {
  const queryClient = new QueryClient({ defaultOptions: { queries: { retry: false } } })
  return render(
    <QueryClientProvider client={queryClient}>
      <MemoryRouter initialEntries={[path]}>
        <AuthProvider>
          <Routes>
            <Route path="/register" element={<RegisterPage />} />
            <Route path="/meals/new" element={<p>Log a meal</p>} />
          </Routes>
        </AuthProvider>
      </MemoryRouter>
    </QueryClientProvider>,
  )
}

describe('RegisterPage', () => {
  beforeEach(() => {
    config.mockReset()
    config.mockResolvedValue({ inviteRequired: true, demo: false })
    me.mockReset()
    register.mockReset()
    // Signed out: the session probe 401s, which is the normal case here.
    me.mockRejectedValue(new ApiError(401, 'Unauthorized'))
  })

  it('requires an invitation code and passes it to the API', async () => {
    const user = userEvent.setup()
    register.mockResolvedValue({ id: 'u1', username: 'newcomer' })
    renderAt('/register')

    await user.type(screen.getByLabelText('Invitation code'), 'abcd-efgh')
    await user.type(screen.getByLabelText('Username'), 'newcomer')
    await user.type(screen.getByLabelText('Password'), 'password1234')
    await user.type(screen.getByLabelText('Confirm password'), 'password1234')
    await user.click(screen.getByRole('button', { name: 'Create account' }))

    await waitFor(() =>
      expect(register).toHaveBeenCalledWith('newcomer', 'password1234', 'abcd-efgh'),
    )
  })

  it('does not ask for a code when sign-up is open', async () => {
    const user = userEvent.setup()
    config.mockResolvedValue({ inviteRequired: false, demo: false })
    register.mockResolvedValue({ id: 'u1', username: 'newcomer' })
    renderAt('/register')

    await waitFor(() => expect(screen.queryByLabelText('Invitation code')).toBeNull())
    await user.type(screen.getByLabelText('Username'), 'newcomer')
    await user.type(screen.getByLabelText('Password'), 'password1234')
    await user.type(screen.getByLabelText('Confirm password'), 'password1234')
    await user.click(screen.getByRole('button', { name: 'Create account' }))

    await waitFor(() => expect(register).toHaveBeenCalledWith('newcomer', 'password1234', ''))
  })

  it('prefills the code from an invite link', async () => {
    renderAt('/register?invite=FKD7-QM24')

    expect(await screen.findByLabelText('Invitation code')).toHaveValue('FKD7-QM24')
  })

  it('shows the server rejection next to the invitation code field', async () => {
    const user = userEvent.setup()
    register.mockRejectedValue(
      new ApiError(400, 'Invalid invitation code', {
        inviteCode: 'That invitation code is not valid.',
      }),
    )
    renderAt('/register')

    await user.type(screen.getByLabelText('Invitation code'), 'ZZZZ-ZZZZ')
    await user.type(screen.getByLabelText('Username'), 'hopeful')
    await user.type(screen.getByLabelText('Password'), 'password1234')
    await user.type(screen.getByLabelText('Confirm password'), 'password1234')
    await user.click(screen.getByRole('button', { name: 'Create account' }))

    expect(await screen.findByRole('alert')).toHaveTextContent('not valid')
  })

  it('does not call the API when the passwords differ', async () => {
    const user = userEvent.setup()
    renderAt('/register')

    await user.type(screen.getByLabelText('Invitation code'), 'ABCD-EFGH')
    await user.type(screen.getByLabelText('Username'), 'mismatch')
    await user.type(screen.getByLabelText('Password'), 'password1234')
    await user.type(screen.getByLabelText('Confirm password'), 'password9999')
    await user.click(screen.getByRole('button', { name: 'Create account' }))

    expect(await screen.findByRole('alert')).toHaveTextContent('do not match')
    expect(register).not.toHaveBeenCalled()
  })
})
