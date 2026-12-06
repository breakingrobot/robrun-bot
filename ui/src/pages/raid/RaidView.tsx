import { ShieldCheck } from 'lucide-react'

import type { RaidBoard } from '@/api/types'
import { useNow } from '@/hooks/use-now'
import { EmptyState } from '@/molecules/EmptyState'
import { Section } from '@/molecules/Section'
import { AlertCard } from '@/pages/raid/AlertCard'
import { BasesSection } from '@/pages/raid/BasesSection'
import { DistrictsSection } from '@/pages/raid/DistrictsSection'
import { RaidHistory } from '@/pages/raid/RaidHistory'

export type RaidViewProps = {
  guildId: string
  board: RaidBoard
  /** Membre du clan avec `raid.alerter` : alerter, répondre, déclarer sa base. */
  canAct: boolean
  /** Lien vers les fiches (`membre.fiche`). */
  sheets: string | undefined
}

export const RaidView = ({ guildId, board, canAct, sheets }: RaidViewProps) => {
  // Le compte à rebours de l'appel au rôle se lit à la seconde.
  const now = useNow(board.open.length > 0 ? 1000 : 30_000)
  return (
    <>
      <Section
        id="en-cours"
        title="Alertes en cours"
        description="Répondez « J’arrive » et rejoignez le vocal de défense."
      >
        {board.open.length === 0 ? (
          <EmptyState title="Aucune alerte en cours" icon={<ShieldCheck aria-hidden />}>
            Une base attaquée ? Alertez depuis sa carte ci-dessous ou avec /raid alerte sur Discord.
          </EmptyState>
        ) : (
          <div className="grid gap-4">
            {board.open.map((alert) => (
              <AlertCard key={alert.id} guildId={guildId} alert={alert} canAct={canAct} sheets={sheets} now={now} />
            ))}
          </div>
        )}
      </Section>
      <BasesSection guildId={guildId} board={board} canAct={canAct} now={now} />
      <DistrictsSection guildId={guildId} />
      <RaidHistory alerts={board.history} />
    </>
  )
}
