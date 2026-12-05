import { Volume2 } from 'lucide-react'

import type { PlayerInGame } from '@/api/types'
import { Card } from '@/atoms/Card'
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/atoms/Table'
import { useNow } from '@/hooks/use-now'
import { formatDuration } from '@/lib/format'
import { hasPerm } from '@/lib/guild'
import { useGuild } from '@/lib/guild-context'
import { MemberName } from '@/molecules/MemberName'
import { MobileCard, MobileCards } from '@/molecules/MobileCards'
import { TeamDot } from '@/molecules/TeamDot'

const Team = ({ player }: { player: PlayerInGame }) =>
  player.team ? (
    <span className="inline-flex min-w-0 items-center gap-1.5">
      <TeamDot color={player.team.color} />
      <span className="truncate">{player.team.name}</span>
    </span>
  ) : (
    <span className="text-ink-subtle">Sans équipe</span>
  )

const Voice = ({ player }: { player: PlayerInGame }) =>
  player.voice ? (
    <span className="inline-flex min-w-0 items-center gap-1.5">
      <Volume2 className="size-3.5 shrink-0 text-staff" aria-hidden />
      <span className="truncate">{player.voice.name}</span>
    </span>
  ) : (
    <span className="text-ink-subtle">—</span>
  )

export type PlayersInGameProps = { players: PlayerInGame[] }

/** Membres en jeu : équipe, temps de jeu de la session, salon vocal (s'il vous est visible sur Discord). */
export const PlayersInGame = ({ players }: PlayersInGameProps) => {
  const { guild } = useGuild()
  const now = useNow(60_000)
  const sheets = hasPerm(guild, 'membre.fiche') ? guild.id : undefined
  const since = (player: PlayerInGame) => formatDuration((now - Date.parse(player.since)) / 1000)
  return (
    <>
      <Card className="hidden py-0 sm:flex">
        <Table>
          <TableHeader>
            <TableRow>
              <TableHead>Membre</TableHead>
              <TableHead>Équipe</TableHead>
              <TableHead>Vocal</TableHead>
              <TableHead className="text-right">En jeu depuis</TableHead>
            </TableRow>
          </TableHeader>
          <TableBody>
            {players.map((player) => (
              <TableRow key={player.member.id}>
                <TableCell>
                  <MemberName member={player.member} guildId={sheets} />
                  {player.steam.personaName && player.steam.personaName !== player.member.name && (
                    <span className="ml-2 text-xs text-ink-subtle">{player.steam.personaName}</span>
                  )}
                </TableCell>
                <TableCell>
                  <Team player={player} />
                </TableCell>
                <TableCell>
                  <Voice player={player} />
                </TableCell>
                <TableCell className="text-right tabular-nums">{since(player)}</TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
      </Card>
      <MobileCards label="Membres en jeu">
        {players.map((player) => (
          <MobileCard
            key={player.member.id}
            title={<MemberName member={player.member} guildId={sheets} />}
            aside={<span className="text-xs text-ink-muted tabular-nums">{since(player)}</span>}
            fields={[
              { label: 'Équipe', value: <Team player={player} /> },
              { label: 'Vocal', value: <Voice player={player} /> },
            ]}
          />
        ))}
      </MobileCards>
    </>
  )
}
