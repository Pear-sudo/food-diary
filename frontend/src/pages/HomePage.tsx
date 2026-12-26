import { Link, Navigate } from 'react-router-dom'
import { useAuth } from '../auth/AuthProvider'
import { TryDemo } from '../components/TryDemo'
import { useSiteConfig } from '../lib/useSiteConfig'
import { usePageTitle } from '../lib/usePageTitle'
import { Button, Card } from '../components/ui'

const steps = [
  {
    title: 'Log what you eat',
    body: 'Record a meal and break it into ingredients. Anything you have logged before autocompletes, so a week of entries takes seconds rather than minutes.',
  },
  {
    title: 'Log what follows',
    body: 'Record bowel movements on the Bristol stool scale — the same seven-type scale your doctor uses — along with any symptoms.',
  },
  {
    title: 'Look for patterns',
    body: 'See meals and outcomes on one timeline, and which ingredients most often precede a bad day. Export the whole period as CSV or PDF for your appointment.',
  },
]

export function HomePage() {
  usePageTitle()
  const { user, initialising } = useAuth()
  const { inviteRequired, demo } = useSiteConfig()

  if (!initialising && user) {
    return <Navigate to="/timeline" replace />
  }

  return (
    <div className="flex flex-col gap-10">
      <section className="max-w-2xl">
        <p className="text-sm font-medium uppercase tracking-wide text-accent-600 dark:text-accent-300">
          A food and symptom diary
        </p>
        <h1 className="mt-2 text-4xl font-semibold tracking-tight text-ink-900 dark:text-ink-50">
          Keep the diary your doctor asked for — without it becoming a chore.
        </h1>
        <p className="mt-4 text-base leading-relaxed text-ink-600 dark:text-ink-300">
          If you are managing a chronic digestive problem, you have probably been told to
          write down what you eat and what happens afterwards. Doing that on paper is
          tedious and hard to read back. This keeps the same record, structured by
          ingredient, so that patterns are actually visible at the end of a month.
        </p>
        {demo && (
          <div className="mt-6">
            <TryDemo />
          </div>
        )}
        <div className="mt-6 flex flex-wrap gap-3">
          <Link to="/register">
            <Button variant={demo ? 'secondary' : 'primary'}>Create an account</Button>
          </Link>
          <Link to="/login">
            <Button variant="secondary">I already have one</Button>
          </Link>
        </div>
        {inviteRequired && (
          <p className="mt-3 text-sm text-ink-500 dark:text-ink-400">
            Sign-up is by invitation only — you will need a code to create an account.
          </p>
        )}
      </section>

      <section>
        <h2 className="text-lg font-semibold text-ink-900 dark:text-ink-50">How it works</h2>
        <div className="mt-4 grid gap-4 md:grid-cols-3">
          {steps.map((step, index) => (
            <Card key={step.title}>
              <span className="grid size-7 place-items-center rounded-full bg-accent-50 text-xs font-bold text-accent-700 dark:bg-accent-700/25 dark:text-accent-200">
                {index + 1}
              </span>
              <h3 className="mt-3 text-sm font-semibold text-ink-900 dark:text-ink-50">
                {step.title}
              </h3>
              <p className="mt-1.5 text-sm leading-relaxed text-ink-600 dark:text-ink-300">
                {step.body}
              </p>
            </Card>
          ))}
        </div>
      </section>

      <section>
        <Card className="bg-ink-100/60 dark:bg-ink-800/40">
          <h2 className="text-sm font-semibold text-ink-900 dark:text-ink-50">
            About your data
          </h2>
          <p className="mt-1.5 max-w-3xl text-sm leading-relaxed text-ink-600 dark:text-ink-300">
            Your diary is private to your account, and your ingredient list is built only
            from what you have typed yourself. Nothing here is a diagnosis: the insights
            page shows correlations across your own small sample, which is a starting
            point for a conversation with your doctor, not a conclusion.
          </p>
        </Card>
      </section>
    </div>
  )
}
