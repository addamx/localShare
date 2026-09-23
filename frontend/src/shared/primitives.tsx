import type { ButtonHTMLAttributes, HTMLAttributes, ReactNode } from 'react'

type ButtonVariant = 'primary' | 'secondary' | 'ghost' | 'icon' | 'text'

export interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: ButtonVariant
  loading?: boolean
}

export function Button({ variant = 'ghost', loading = false, className = '', disabled, type = 'button', children, ...props }: ButtonProps) {
  const variants: Record<ButtonVariant, string> = {
    primary: 'border-[#d7f36b] bg-[#d7f36b] text-[#101113] hover:bg-[#e3fa91]',
    secondary: 'border-[#2d3036] bg-transparent text-[#f1f2f3] hover:bg-[#22252a]',
    ghost: 'border-transparent bg-transparent text-inherit',
    icon: 'border-transparent bg-transparent p-0 text-inherit',
    text: 'border-transparent bg-transparent text-inherit',
  }
  const classes = ['inline-flex items-center justify-center gap-[7px] border font-inherit cursor-pointer disabled:cursor-not-allowed disabled:opacity-50', variants[variant], className].filter(Boolean).join(' ')
  return (
    <button
      {...props}
      className={classes}
      type={type}
      disabled={disabled || loading}
      aria-busy={loading || undefined}
    >
      {children}
    </button>
  )
}

export interface EmptyStateProps extends Omit<HTMLAttributes<HTMLDivElement>, 'title'> {
  icon?: ReactNode
  title: ReactNode
  description?: ReactNode
}

export function EmptyState({ icon, title, description, className = '', ...props }: EmptyStateProps) {
  const classes = ['grid justify-items-center gap-[7px] text-center', className].filter(Boolean).join(' ')
  return (
    <div {...props} className={classes}>
      {icon && <span className="inline-flex items-center justify-center" aria-hidden="true">{icon}</span>}
      <strong className="font-semibold">{title}</strong>
      {description && <span className="text-[#687386]">{description}</span>}
    </div>
  )
}

export interface ProgressProps extends HTMLAttributes<HTMLDivElement> {
  value?: number
  label?: ReactNode
  indeterminate?: boolean
}

export function Progress({ value = 0, label, indeterminate = false, className = '', ...props }: ProgressProps) {
  const classes = ['grid gap-[6px]', className].filter(Boolean).join(' ')
  const clampedValue = Math.max(0, Math.min(100, value))
  return (
    <div {...props} className={classes} role="progressbar" aria-valuemin={0} aria-valuemax={100} aria-valuenow={indeterminate ? undefined : clampedValue}>
      <div className="h-1 overflow-hidden rounded-full bg-[#3559e81c]"><span className={`block h-full rounded-[inherit] bg-[#3559e8] transition-[width] duration-200 ${indeterminate ? 'w-[42%] animate-[ui-progress-slide_1.1s_ease-in-out_infinite]' : ''}`} style={{ width: indeterminate ? undefined : `${clampedValue}%` }} /></div>
      {label && <span className="text-xs text-[#687386]">{label}</span>}
    </div>
  )
}

export interface ToastProps extends HTMLAttributes<HTMLDivElement> {
  tone?: 'info' | 'success' | 'error'
  children: ReactNode
}

export function Toast({ tone = 'info', className = '', children, role = 'status', ...props }: ToastProps) {
  const tones = { info: 'text-[#3559e8]', success: 'text-[#168565]', error: 'text-[#9a3041]' }
  const classes = ['rounded-[10px]', tones[tone], className].filter(Boolean).join(' ')
  return <div {...props} className={classes} role={role}>{children}</div>
}
