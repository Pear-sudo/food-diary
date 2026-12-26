import { Link } from 'react-router-dom'
import { useAuth } from '../auth/AuthProvider'
import { usePageTitle } from '../lib/usePageTitle'
import { Button, Card, PageHeader } from '../components/ui'

/**
 * A mistyped or stale URL used to redirect silently to the home page, which looks
 * like the app losing the entry rather than the address being wrong.
 */
export function NotFoundPage() {
  usePageTitle('Page not found')
  const { user } = useAuth()

  return (
    <div className="mx-auto max-w-md">
      <PageHeader
        title="Page not found"
        description="That address does not match anything in the diary. It may be an old link, or an entry that has since been deleted."
      />
      <Card>
        <div className="flex flex-wrap gap-3">
          <Link to={user ? '/timeline' : '/'}>
            <Button>{user ? 'Back to your diary' : 'Back to the start'}</Button>
          </Link>
          {user && (
            <Link to="/meals/new">
              <Button variant="secondary">Log a meal</Button>
            </Link>
          )}
        </div>
      </Card>
    </div>
  )
}
