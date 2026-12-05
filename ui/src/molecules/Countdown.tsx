import { useNow } from '@/hooks/use-now'
import { countdown } from '@/lib/clan'

export type CountdownProps = {
  /** Secondes restantes au moment de la réponse du serveur. */
  secondsLeft: number | null
  /** Heure de la réponse (`dataUpdatedAt` de TanStack Query). */
  fetchedAt: number
}

/** Compte à rebours du wipe, rafraîchi toutes les 30 secondes sans recharger les données. */
export const Countdown = ({ secondsLeft, fetchedAt }: CountdownProps) => {
  const now = useNow()
  const left = secondsLeft === null ? null : secondsLeft - Math.max(0, (now - fetchedAt) / 1000)
  return <span className="tabular-nums">{countdown(left !== null && left <= 0 ? null : left)}</span>
}
