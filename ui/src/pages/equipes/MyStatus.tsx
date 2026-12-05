// Votre situation dans le cycle : compte Steam à lier, place occupée, créneau habituel.

import { Link2 } from 'lucide-react'

import { steamLinkHref } from '@/api/queries-clan'
import { Button } from '@/atoms/Button'
import { hasPerm } from '@/lib/guild'
import { useGuild } from '@/lib/guild-context'
import { useBoard } from '@/pages/equipes/board-context'

export const MyStatus = () => {
  const { guild } = useGuild()
  const { board } = useBoard()
  const { me } = board
  const teamName = (id: string) => board.teams.find((team) => team.id === id)?.name ?? 'une équipe'
  if (!hasPerm(guild, 'equipe.rejoindre')) return null
  if (!me.linked) {
    return (
      <div className="flex flex-wrap items-center gap-3 rounded-xl border border-internal/40 bg-internal-soft px-4 py-3 text-sm">
        <p className="min-w-0 flex-1 text-ink">
          Liez votre compte Steam pour rejoindre une équipe ou la réserve : le bot suit qui est en jeu grâce à lui.
        </p>
        <Button asChild size="sm">
          {/* Connexion Steam : page du bot, hors du site. */}
          <a href={steamLinkHref(guild.id)}>
            <Link2 aria-hidden /> Lier mon compte Steam
          </a>
        </Button>
      </div>
    )
  }
  const place = me.titulaireOf
    ? `Titulaire de ${teamName(me.titulaireOf)}`
    : me.inReserve
      ? 'Dans la réserve'
      : 'Sans équipe pour ce cycle'
  const subs = me.remplacantOf.map(teamName)
  return (
    <p className="rounded-xl border bg-card px-4 py-3 text-sm text-ink-muted">
      <span className="font-medium text-ink">{place}</span>
      {subs.length > 0 && <> · remplaçant de {subs.join(', ')}</>}
      {me.slot ? <> · créneau « {me.slot} »</> : <> · aucun créneau habituel (réglable sur votre fiche)</>}
    </p>
  )
}
