// Temps de jeu total relevé sur Steam (une fois par jour), à côté du temps mesuré par le bot, qui reste celui
// des cycles, des jours et de la carte de chaleur. Détails de jeu privés : la marche à suivre.

import type { SteamPlaytime } from '@/api/types'
import { formatHours, formatRelative } from '@/lib/format'
import { StatCard } from '@/molecules/StatCard'
import { StatGrid } from '@/molecules/StatGrid'

export type SteamTotalsProps = {
  reading: SteamPlaytime | null
  /** C'est la fiche de la personne connectée. */
  me: boolean
}

export const SteamTotals = ({ reading, me }: SteamTotalsProps) => {
  if (!reading) {
    return <p className="text-xs text-ink-subtle">Temps total Steam : pas encore relevé (une fois par jour).</p>
  }
  const checked = `Relevé ${formatRelative(reading.checkedAt)}`
  if (reading.private || reading.totalMinutes === null) {
    const who = me ? 'Sur votre profil Steam' : 'Sur son profil Steam, le membre doit ouvrir'
    return (
      <div role="note" className="rounded-xl border border-dashed px-4 py-3 text-sm">
        <p className="font-medium text-ink">Détails de jeu privés sur Steam</p>
        <p className="mt-1 text-ink-muted">
          {`${who} : Modifier le profil → Paramètres de confidentialité, puis mettre « Mon profil » et « Détails du jeu » sur Public. Le temps total revient au relevé suivant (une fois par jour).`}
        </p>
        <p className="mt-1 text-xs text-ink-subtle">{checked}</p>
      </div>
    )
  }
  return (
    <StatGrid>
      <StatCard label="Temps total Steam" value={formatHours(reading.totalMinutes * 60)} hint={checked} />
      <StatCard label="2 dernières semaines (Steam)" value={formatHours((reading.recentMinutes ?? 0) * 60)} />
    </StatGrid>
  )
}
