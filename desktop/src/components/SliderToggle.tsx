interface SliderToggleProps {
  checked: boolean
  onChange: (checked: boolean) => void
  disabled?: boolean
  testId?: string
  ariaLabel: string
  accent?: 'obsidian' | 'terracotta' | 'green'
}

export function SliderToggle({
  checked,
  onChange,
  disabled = false,
  testId,
  ariaLabel,
  accent = 'obsidian',
}: SliderToggleProps) {
  const checkedTrack =
    accent === 'terracotta'
      ? 'peer-checked:bg-[#1D4ED8]'
      : accent === 'green'
        ? 'peer-checked:bg-[#15803D]'
        : 'peer-checked:bg-[#141413]'

  return (
    <span
      className={`relative inline-flex h-[22px] w-[40px] shrink-0 items-center ${
        disabled ? 'opacity-50' : ''
      }`}
    >
      <input
        type="checkbox"
        role="switch"
        data-testid={testId}
        aria-label={ariaLabel}
        checked={checked}
        disabled={disabled}
        onChange={(e) => onChange(e.target.checked)}
        className="peer absolute inset-0 z-10 h-full w-full cursor-pointer opacity-0 disabled:cursor-not-allowed"
      />
      <span
        aria-hidden="true"
        className={`pointer-events-none h-full w-full rounded-full bg-[#E4DFD7] transition-colors duration-200 ease-out peer-focus-visible:ring-2 peer-focus-visible:ring-[#1D4ED8]/50 ${checkedTrack}`}
      />
      <span
        aria-hidden="true"
        className="pointer-events-none absolute left-[3px] h-[16px] w-[16px] rounded-full bg-white shadow-xs transition-transform duration-200 ease-out peer-checked:translate-x-[18px]"
      />
    </span>
  )
}
