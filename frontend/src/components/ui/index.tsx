import type { ReactNode, SelectHTMLAttributes, TextareaHTMLAttributes } from 'react'
import type { ButtonHTMLAttributes, InputHTMLAttributes } from 'react'

/** Shared classes so every control lines up and focuses the same way. */
const controlBase =
  'w-full rounded-lg border border-ink-300 bg-white px-3 py-2 text-sm text-ink-900 ' +
  'placeholder:text-ink-400 transition-colors ' +
  'focus:border-accent-500 focus:outline-none focus:ring-2 focus:ring-accent-500/30 ' +
  'disabled:cursor-not-allowed disabled:opacity-60 ' +
  'dark:border-ink-700 dark:bg-ink-900 dark:text-ink-100 dark:placeholder:text-ink-500'

export function cx(...values: (string | false | null | undefined)[]): string {
  return values.filter(Boolean).join(' ')
}

type ButtonVariant = 'primary' | 'secondary' | 'ghost' | 'danger'

const buttonVariants: Record<ButtonVariant, string> = {
  primary:
    'bg-accent-600 text-white hover:bg-accent-700 focus-visible:outline-accent-600 ' +
    'dark:bg-accent-500 dark:hover:bg-accent-600',
  secondary:
    'border border-ink-300 bg-white text-ink-800 hover:bg-ink-100 ' +
    'dark:border-ink-700 dark:bg-ink-900 dark:text-ink-100 dark:hover:bg-ink-800',
  ghost: 'text-ink-700 hover:bg-ink-100 dark:text-ink-200 dark:hover:bg-ink-800',
  danger:
    'border border-transparent bg-transparent text-band-loose hover:bg-band-loose/10',
}

interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: ButtonVariant
}

export function Button({ variant = 'primary', className, ...props }: ButtonProps) {
  return (
    <button
      {...props}
      className={cx(
        'inline-flex items-center justify-center gap-2 rounded-lg px-4 py-2 text-sm font-medium',
        'transition-colors disabled:cursor-not-allowed disabled:opacity-60',
        buttonVariants[variant],
        className,
      )}
    />
  )
}

interface FieldProps {
  label: string
  htmlFor?: string
  error?: string | undefined
  hint?: string | undefined
  children: ReactNode
}

export function Field({ label, htmlFor, error, hint, children }: FieldProps) {
  return (
    <div className="flex flex-col gap-1.5">
      <label htmlFor={htmlFor} className="text-sm font-medium text-ink-700 dark:text-ink-200">
        {label}
      </label>
      {children}
      {hint && !error && <p className="text-xs text-ink-500 dark:text-ink-400">{hint}</p>}
      {error && (
        <p role="alert" className="text-xs font-medium text-band-loose">
          {error}
        </p>
      )}
    </div>
  )
}

export function Input({ className, ...props }: InputHTMLAttributes<HTMLInputElement>) {
  return <input {...props} className={cx(controlBase, className)} />
}

export function Textarea({ className, ...props }: TextareaHTMLAttributes<HTMLTextAreaElement>) {
  return <textarea {...props} className={cx(controlBase, 'min-h-20 resize-y', className)} />
}

export function Select({ className, ...props }: SelectHTMLAttributes<HTMLSelectElement>) {
  return <select {...props} className={cx(controlBase, 'cursor-pointer', className)} />
}

export function Card({ className, children }: { className?: string; children: ReactNode }) {
  return (
    <div
      className={cx(
        'rounded-xl border border-ink-200 bg-white p-6 shadow-sm',
        'dark:border-ink-800 dark:bg-ink-900',
        className,
      )}
    >
      {children}
    </div>
  )
}

export function PageHeader({ title, description }: { title: string; description?: string }) {
  return (
    <header className="mb-6">
      <h1 className="text-2xl font-semibold tracking-tight text-ink-900 dark:text-ink-50">
        {title}
      </h1>
      {description && (
        <p className="mt-1 max-w-2xl text-sm text-ink-500 dark:text-ink-400">{description}</p>
      )}
    </header>
  )
}

export function Alert({ kind = 'error', children }: { kind?: 'error' | 'success'; children: ReactNode }) {
  const styles =
    kind === 'error'
      ? 'border-band-loose/40 bg-band-loose/10 text-band-loose'
      : 'border-band-normal/40 bg-band-normal/10 text-band-normal'
  return (
    <div role="alert" className={cx('rounded-lg border px-3 py-2 text-sm', styles)}>
      {children}
    </div>
  )
}

export function EmptyState({ title, children }: { title: string; children?: ReactNode }) {
  return (
    <div className="rounded-xl border border-dashed border-ink-300 px-6 py-12 text-center dark:border-ink-700">
      <p className="text-sm font-medium text-ink-700 dark:text-ink-200">{title}</p>
      {children && <div className="mt-2 text-sm text-ink-500 dark:text-ink-400">{children}</div>}
    </div>
  )
}

export function Spinner({ label = 'Loading' }: { label?: string }) {
  return (
    <div className="flex items-center gap-2 text-sm text-ink-500 dark:text-ink-400">
      <span
        aria-hidden
        className="size-4 animate-spin rounded-full border-2 border-ink-300 border-t-accent-500"
      />
      <span>{label}…</span>
    </div>
  )
}
