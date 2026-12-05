// Braquages : butin, temps pour tout ouvrir, matériel, rentabilité, et « Lancer en op ».

import { Banknote } from 'lucide-react'
import { useState } from 'react'

import type { FicheView } from '@/api/types'
import { ToggleGroup, ToggleGroupItem } from '@/atoms/ToggleGroup'
import { heistDuration, profit } from '@/lib/encyclopedie'
import { formatMoney } from '@/lib/format'
import { EmptyState } from '@/molecules/EmptyState'
import { Section } from '@/molecules/Section'
import { FicheDialog } from '@/pages/encyclopedie/FicheDialog'
import { FicheMeta } from '@/pages/encyclopedie/FicheMeta'
import { LaunchOpDialog } from '@/pages/encyclopedie/LaunchOpDialog'

export type HeistsSectionProps = {
  guildId: string
  fiches: FicheView[]
  canEdit: boolean
  canLaunchOp: boolean
}

const UNKNOWN = 'inconnu'

export const HeistsSection = ({ guildId, fiches, canEdit, canLaunchOp }: HeistsSectionProps) => {
  const heists = fiches.filter((fiche) => fiche.kind === 'braquage')
  const [players, setPlayers] = useState(3)
  return (
    <Section
      id="braquages"
      title="Braquages"
      description="Butin garanti et temps pour tout ouvrir. La rentabilité se calcule pour la taille du groupe."
      actions={
        <>
          <ToggleGroup
            type="single"
            aria-label="Joueurs dans le groupe"
            value={String(players)}
            onValueChange={(value) => value && setPlayers(Number(value))}
          >
            {[1, 2, 3].map((value) => (
              <ToggleGroupItem key={value} value={String(value)} aria-label={`${value} joueur(s)`}>
                {value === 1 ? 'Solo' : value === 2 ? 'Duo' : 'Trio'}
              </ToggleGroupItem>
            ))}
          </ToggleGroup>
          {canEdit && <FicheDialog guildId={guildId} kind="braquage" />}
        </>
      }
    >
      {heists.length === 0 ? (
        <EmptyState title="Aucun braquage" icon={<Banknote aria-hidden />}>
          Un lieutenant ajoute les braquages et leur matériel.
        </EmptyState>
      ) : (
        <ul className="grid gap-2 sm:grid-cols-2">
          {heists.map((heist) => {
            const gain = profit(heist.price, heist.durationSeconds, players)
            return (
              <li key={heist.id} className="grid gap-1.5 rounded-xl border bg-card px-4 py-3 shadow-xs">
                <span className="font-semibold text-ink">{heist.name}</span>
                <p className="text-sm text-ink-muted">
                  Butin {heist.price === null ? UNKNOWN : formatMoney(heist.price)} · temps{' '}
                  {heist.durationSeconds === null ? UNKNOWN : heistDuration(heist.durationSeconds)}
                </p>
                <p className="text-sm text-ink-muted">
                  Matériel : {heist.material.length > 0 ? heist.material.join(' · ') : UNKNOWN}
                </p>
                {gain && (
                  <p className="text-sm font-medium text-ink">
                    {formatMoney(gain.perMinute)} / min · {formatMoney(gain.perPlayer)} chacun
                  </p>
                )}
                {heist.notes && <p className="text-sm text-ink-muted">{heist.notes}</p>}
                <FicheMeta fiche={heist} />
                {(canLaunchOp || canEdit) && (
                  <div className="flex flex-wrap gap-2">
                    {canLaunchOp && <LaunchOpDialog guildId={guildId} heist={heist} />}
                    {canEdit && <FicheDialog guildId={guildId} kind="braquage" fiche={heist} />}
                  </div>
                )}
              </li>
            )
          })}
        </ul>
      )}
    </Section>
  )
}
