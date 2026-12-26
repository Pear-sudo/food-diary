/** Shown on every page of a demo. */
export function DemoNotice({ endsAt }: { endsAt: string }) {
  const time = new Date(endsAt).toLocaleString(undefined, {
    weekday: 'long',
    hour: 'numeric',
    minute: '2-digit',
  })
  return (
    <p
      role="note"
      className="border-b border-amber-200 bg-amber-50 px-4 py-2 text-center text-sm text-amber-900 dark:border-amber-900 dark:bg-amber-950 dark:text-amber-100"
    >
      <strong>Demo with sample data.</strong> Please don&rsquo;t enter real health data. This diary is
      deleted when you leave the demo, or on {time}.
    </p>
  )
}
