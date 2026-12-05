import { colorHex } from '@/lib/clan'
import { cn } from '@/lib/utils'

export type TeamDotProps = { color: number | null; className?: string }

/** Pastille de la couleur d'une équipe (gris sans couleur). */
export const TeamDot = ({ color, className }: TeamDotProps) => (
  <span
    aria-hidden
    className={cn('inline-block size-2.5 shrink-0 rounded-full bg-ink-subtle/40', className)}
    style={colorHex(color) ? { backgroundColor: colorHex(color) ?? undefined } : undefined}
  />
)
