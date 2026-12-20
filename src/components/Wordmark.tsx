interface WordmarkProps {
  className?: string
  size?: 'sm' | 'md' | 'lg'
}

export function Wordmark({ className = '', size = 'md' }: WordmarkProps) {
  const dim =
    size === 'sm' ? 'h-6 w-6' : size === 'lg' ? 'h-8 w-8' : 'h-7 w-7'

  return (
    <img
      src="/filo-logo.png"
      alt="Fi/o"
      draggable={false}
      className={`inline-block shrink-0 select-none object-contain ${dim} ${className}`}
    />
  )
}
