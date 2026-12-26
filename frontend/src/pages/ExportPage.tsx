import { useMemo } from 'react'
import { useRangeParam } from '../lib/useRangeParam'
import { useState } from 'react'
import { diaryApi } from '../api/endpoints'
import { downloadFile } from '../api/client'
import { RangePicker } from '../components/RangePicker'
import { rangeStart } from '../lib/datetime'
import { usePageTitle } from '../lib/usePageTitle'
import { Alert, Button, Card, PageHeader } from '../components/ui'

export function ExportPage() {
  usePageTitle('Export')
  const [days, setDays] = useRangeParam('export', 30)
  const from = useMemo(() => rangeStart(days), [days])
  const timeZone = Intl.DateTimeFormat().resolvedOptions().timeZone

  const [busy, setBusy] = useState<'csv' | 'pdf' | null>(null)
  const [error, setError] = useState<string | null>(null)

  async function download(format: 'csv' | 'pdf') {
    setBusy(format)
    setError(null)
    try {
      await downloadFile(diaryApi.exportUrl(format, { from }), `food-diary.${format}`)
    } catch {
      setError(`Could not produce the ${format.toUpperCase()}. Please try again.`)
    } finally {
      setBusy(null)
    }
  }

  return (
    <div className="mx-auto max-w-2xl">
      <PageHeader
        title="Export your diary"
        description="Take a readable copy to your appointment, or keep one for your own records."
      />
      <Card>
        <div className="flex flex-col gap-5">
          {error && <Alert>{error}</Alert>}
          <div>
            <h2 className="text-sm font-medium text-ink-700 dark:text-ink-200">Period</h2>
            <div className="mt-2">
              <RangePicker value={days} onChange={setDays} />
            </div>
            <p className="mt-2 text-xs text-ink-500 dark:text-ink-400">
              Times are written in your current time zone ({timeZone}), so an entry at
              11pm reads as 11pm rather than shifted into UTC.
            </p>
          </div>

          <div className="grid gap-3 sm:grid-cols-2">
            <div className="rounded-lg border border-ink-200 p-4 dark:border-ink-700">
              <h3 className="text-sm font-semibold text-ink-900 dark:text-ink-50">PDF</h3>
              <p className="mt-1 text-xs leading-relaxed text-ink-500 dark:text-ink-400">
                A formatted report: a summary, the ingredients most associated with
                difficult days, and the full list of entries. Best for handing to a doctor.
              </p>
              <Button
                className="mt-3 w-full"
                disabled={busy !== null}
                onClick={() => void download('pdf')}
              >
                {busy === 'pdf' ? 'Preparing…' : 'Download PDF'}
              </Button>
            </div>

            <div className="rounded-lg border border-ink-200 p-4 dark:border-ink-700">
              <h3 className="text-sm font-semibold text-ink-900 dark:text-ink-50">CSV</h3>
              <p className="mt-1 text-xs leading-relaxed text-ink-500 dark:text-ink-400">
                One row per entry. Best if you or a dietitian want to sort and filter it in
                a spreadsheet.
              </p>
              <Button
                variant="secondary"
                className="mt-3 w-full"
                disabled={busy !== null}
                onClick={() => void download('csv')}
              >
                {busy === 'csv' ? 'Preparing…' : 'Download CSV'}
              </Button>
            </div>
          </div>
        </div>
      </Card>
    </div>
  )
}
