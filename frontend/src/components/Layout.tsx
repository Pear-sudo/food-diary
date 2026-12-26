import type { ReactNode } from 'react'
import { Link, NavLink, useNavigate } from 'react-router-dom'
import { useAuth } from '../auth/AuthProvider'
import { DemoNotice } from './DemoNotice'
import { Button, cx } from './ui'

const navItems = [
  { to: '/timeline', label: 'Timeline' },
  { to: '/meals/new', label: 'Log meal' },
  { to: '/ingredients', label: 'Ingredients' },
  { to: '/stool/new', label: 'Log stool' },
  { to: '/symptoms/new', label: 'Log symptom' },
  { to: '/insights', label: 'Insights' },
  { to: '/export', label: 'Export' },
]

/**
 * The nav links, rendered twice: inline on a wide screen, and as a single
 * horizontally scrollable row underneath the brand on a narrow one. Letting the
 * original single flex row wrap put every link on its own line on a phone, so the
 * header alone filled most of the screen before any diary content appeared.
 */
function NavLinks() {
  return (
    <>
      {navItems.map((item) => (
        <NavLink
          key={item.to}
          to={item.to}
          className={({ isActive }) =>
            cx(
              'whitespace-nowrap rounded-md px-2.5 py-1.5 text-sm transition-colors',
              isActive
                ? 'bg-accent-50 font-medium text-accent-700 dark:bg-accent-700/25 dark:text-accent-100'
                : 'text-ink-600 hover:bg-ink-100 hover:text-ink-900 dark:text-ink-300 dark:hover:bg-ink-800 dark:hover:text-ink-50',
            )
          }
        >
          {item.label}
        </NavLink>
      ))}
    </>
  )
}

export function Layout({ children }: { children: ReactNode }) {
  const { user, logout } = useAuth()
  const navigate = useNavigate()

  async function handleLogout() {
    await logout()
    navigate('/')
  }

  return (
    <div className="min-h-dvh bg-ink-50 dark:bg-ink-950">
      <header className="border-b border-ink-200 bg-white/80 backdrop-blur dark:border-ink-800 dark:bg-ink-900/80">
        <div className="mx-auto max-w-5xl px-4">
          <div className="flex items-center gap-3 py-3">
            <Link to={user ? '/timeline' : '/'} className="flex items-center gap-2">
              <span
                aria-hidden
                className="grid size-7 place-items-center rounded-md bg-accent-600 text-xs font-bold text-white"
              >
                fd
              </span>
              <span className="text-sm font-semibold tracking-tight text-ink-900 dark:text-ink-50">
                Food &amp; Digestion Diary
              </span>
            </Link>

            {user && (
              <nav className="hidden flex-1 items-center gap-1 md:flex" aria-label="Main">
                <NavLinks />
              </nav>
            )}

            <div className="ml-auto flex items-center gap-2">
              {user ? (
                <>
                  <span className="hidden text-sm text-ink-500 sm:inline dark:text-ink-400">
                    {user.demoEndsAt ? 'Demo' : user.username}
                  </span>
                  <Button variant="secondary" onClick={handleLogout}>
                    {user.demoEndsAt ? 'Leave demo' : 'Sign out'}
                  </Button>
                </>
              ) : (
                <>
                  <Link to="/login">
                    <Button variant="ghost">Sign in</Button>
                  </Link>
                  <Link to="/register">
                    <Button>Create account</Button>
                  </Link>
                </>
              )}
            </div>
          </div>

          {user && (
            // One scrollable row on a phone rather than seven stacked lines.
            <nav
              className="-mx-4 overflow-x-auto px-4 pb-2 md:hidden [scrollbar-width:none] [&::-webkit-scrollbar]:hidden"
              aria-label="Main"
            >
              <div className="flex w-max items-center gap-1">
                <NavLinks />
              </div>
            </nav>
          )}
        </div>
      </header>

      {user?.demoEndsAt && <DemoNotice endsAt={user.demoEndsAt} />}

      <main className="mx-auto max-w-5xl px-4 py-8">{children}</main>

      <footer className="mx-auto max-w-5xl px-4 pb-10 pt-4">
        <p className="text-xs text-ink-500 dark:text-ink-400">
          This diary is a record-keeping tool, not a medical device. It does not diagnose
          anything — share it with your doctor rather than acting on it alone.
        </p>
        {/* The AGPL entitles everyone using a hosted copy to its source, so a modified
            copy must link to its own. */}
        <p className="mt-2 text-xs text-ink-500 dark:text-ink-400">
          <a
            href="https://github.com/Pear-sudo/food-diary"
            target="_blank"
            rel="noreferrer"
            className="underline hover:text-ink-800 dark:hover:text-ink-100"
          >
            Source code
          </a>{' '}
          under the AGPL-3.0 license.
        </p>
      </footer>
    </div>
  )
}
