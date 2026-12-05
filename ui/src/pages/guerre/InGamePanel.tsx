import type { MemberRef, PlayerInGame } from '@/api/types'
import { More, Panel } from '@/pages/guerre/Panel'

/** Joueurs listés au plus : l'écran ne défile pas. */
const MAX_PLAYERS = 12

export type InGamePanelProps = { players: PlayerInGame[]; missing: MemberRef[] }

/** Qui est en jeu, et qui a répondu Présent sans y être encore. */
export const InGamePanel = ({ players, missing }: InGamePanelProps) => (
  <Panel title={`En jeu · ${players.length}`} label="En jeu">
    {players.length === 0 ? (
      <p className="text-xl text-ink-muted">Personne n’est en jeu.</p>
    ) : (
      <ul className="grid grid-cols-2 gap-x-4 text-xl">
        {players.slice(0, MAX_PLAYERS).map((player) => (
          <li key={player.member.id} className="truncate">
            {player.member.name}
            {player.team && <span className="text-base text-ink-muted"> · {player.team.name}</span>}
          </li>
        ))}
      </ul>
    )}
    <More count={players.length - MAX_PLAYERS} />
    {missing.length > 0 && (
      <p className="text-lg text-internal">Pas encore en jeu : {missing.map((member) => member.name).join(', ')}</p>
    )}
  </Panel>
)
