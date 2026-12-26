import { render, screen } from '@testing-library/react'
import { MemoryRouter, Route, Routes } from 'react-router-dom'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { describe, expect, it, vi } from 'vitest'
import App from '../../App'
import { AuthProvider } from '../../auth/AuthProvider'

vi.mock('../../api/endpoints', () => ({
  authApi: { me: vi.fn().mockRejectedValue(new Error('signed out')), login: vi.fn(), logout: vi.fn(), register: vi.fn() },
  diaryApi: { timeline: vi.fn(), insights: vi.fn(), exportUrl: vi.fn() },
  ingredientApi: { autocomplete: vi.fn(), listAll: vi.fn(), create: vi.fn(), rename: vi.fn(), remove: vi.fn() },
  mealApi: {}, stoolApi: {}, symptomApi: {},
}))

describe('unknown routes', () => {
  it('explains that the address is wrong instead of silently redirecting', async () => {
    const queryClient = new QueryClient({ defaultOptions: { queries: { retry: false } } })
    render(
      <QueryClientProvider client={queryClient}>
        <MemoryRouter initialEntries={['/some/deleted/entry']}>
          <AuthProvider>
            <Routes>
              <Route path="*" element={<App />} />
            </Routes>
          </AuthProvider>
        </MemoryRouter>
      </QueryClientProvider>,
    )

    // Redirecting to the home page looked like the app had lost the entry.
    expect(await screen.findByText('Page not found')).toBeInTheDocument()
  })
})
