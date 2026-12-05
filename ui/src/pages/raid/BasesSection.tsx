import { MapPin, Siren } from 'lucide-react'

import { useRaiseRaidAlert } from '@/api/queries-raid'
import type { RaidBoard } from '@/api/types'
import { Badge } from '@/atoms/Badge'
import { Button } from '@/atoms/Button'
import { formatRelative } from '@/lib/format'
import { ConfirmAction } from '@/molecules/ConfirmAction'
import { EmptyState } from '@/molecules/EmptyState'
import { Section } from '@/molecules/Section'
import { BaseDialog } from '@/pages/raid/BaseDialog'

export type BasesSectionProps = {
  guildId: string
  board: RaidBoard
  /** Membre du clan : alerter, déclarer une base. */
  canAct: boolean
  now: number
}

/** Bases des équipes du cycle : alerte en un clic, base de son équipe à déclarer ou corriger. */
export const BasesSection = ({ guildId, board, canAct, now }: BasesSectionProps) => {
  const raise = useRaiseRaidAlert(guildId)
  const declarable = new Set(board.teams.map((team) => team.id))
  const alerted = new Set(board.open.flatMap((alert) => (alert.baseId ? [alert.baseId] : [])))
  const mine = new Set(board.myBaseIds)
  const missing = canAct ? board.teams.filter((team) => !board.bases.some((base) => base.teamId === team.id)) : []
  return (
    <Section
      id="bases"
      title="Bases du cycle"
      description="Une base par équipe, déclarée par ses titulaires. N’importe quel membre peut alerter sur n’importe quelle base."
      actions={
        missing.length > 0 ? (
          <div className="flex flex-wrap gap-2">
            {missing.map((team) => (
              <BaseDialog key={team.id} guildId={guildId} team={team} />
            ))}
          </div>
        ) : undefined
      }
    >
      {board.bases.length === 0 ? (
        <EmptyState title="Aucune base déclarée" icon={<MapPin aria-hidden />}>
          Les titulaires d’une équipe déclarent sa base ici ou avec « Base de mon équipe » sur Discord.
        </EmptyState>
      ) : (
        <ul className="grid gap-2 sm:grid-cols-2">
          {board.bases.map((base) => (
            <li key={base.id} className="grid gap-2 rounded-xl border bg-card px-4 py-3 shadow-xs">
              <div className="flex flex-wrap items-center gap-2">
                <span className="font-semibold text-ink">{base.teamName}</span>
                {mine.has(base.id) && <Badge variant="brand">Votre équipe</Badge>}
                {alerted.has(base.id) && <Badge variant="danger">Alerte en cours</Badge>}
              </div>
              <p className="text-sm text-ink-muted">{base.label}</p>
              <p className="text-xs text-ink-subtle">
                Mise à jour par {base.updatedBy.name}, {formatRelative(base.updatedAt, now)}
              </p>
              {canAct && (
                <div className="flex flex-wrap gap-2">
                  {!alerted.has(base.id) && (
                    <ConfirmAction
                      trigger={
                        <Button size="sm" variant="destructive">
                          <Siren aria-hidden /> Alerter
                        </Button>
                      }
                      title={`Raid sur la base « ${base.teamName} » ?`}
                      description="Les défenseurs en jeu sont prévenus tout de suite, puis tout le rôle Défense au bout d’une minute sans réponse."
                      confirm="Oui, alerter"
                      pending={raise.isPending}
                      onConfirm={() => raise.mutate(base.id)}
                    />
                  )}
                  {declarable.has(base.teamId) && (
                    <BaseDialog guildId={guildId} team={{ id: base.teamId, name: base.teamName }} base={base} />
                  )}
                </div>
              )}
            </li>
          ))}
        </ul>
      )}
    </Section>
  )
}
