// Glisser-déposer du tableau des équipes (staff) : déplacement d'un membre → requêtes à envoyer,
// dans l'ordre. Règles du bot : titulaire dans une seule équipe du cycle, remplaçant dans
// plusieurs, la réserve refuse un titulaire.

import type { BoardAction } from '@/api/queries-clan'
import type { TeamRole } from '@/api/types'

/** Place sur le tableau : la réserve, ou une équipe et un rôle. */
export type Spot = { kind: 'reserve' } | { kind: 'team'; teamId: string; role: TeamRole }

export type Dragged = { userId: string; from: Spot }

export const sameSpot = (a: Spot, b: Spot) =>
  a.kind === 'reserve' ? b.kind === 'reserve' : b.kind === 'team' && a.teamId === b.teamId && a.role === b.role

/** Requêtes qui déplacent `dragged` vers `to` ; vide si rien ne change. */
export const moveActions = ({ userId, from }: Dragged, to: Spot): BoardAction[] => {
  if (sameSpot(from, to)) return []
  const arrive: BoardAction =
    to.kind === 'reserve'
      ? { kind: 'reserve-join', userId }
      : { kind: 'join', teamId: to.teamId, body: { role: to.role, userId } }
  // Depuis la réserve, ou dans la même équipe : l'inscription suffit. Le bot sort de la réserve un
  // titulaire ; un remplaçant y reste, disponible pour compléter un autre trio (règle du bot).
  if (from.kind === 'reserve' || (to.kind === 'team' && to.teamId === from.teamId)) return [arrive]
  const leave: BoardAction = { kind: 'leave', teamId: from.teamId, userId }
  // Un titulaire libère sa place d'abord : sinon le bot refuse le second trio ou la réserve.
  if (from.role === 'titulaire' && (to.kind === 'reserve' || to.role === 'titulaire')) return [leave, arrive]
  // Sinon, inscrit d'abord : un refus ne lui fait pas perdre sa place actuelle.
  return [arrive, leave]
}

/**
 * Déplacement refusé d'avance (message), sinon `null`. Un trio complet refuse tout nouveau titulaire :
 * mieux vaut ne rien envoyer que libérer d'abord l'ancienne place (une équipe vidée est supprimée).
 */
export const moveRefusal = ({ from }: Dragged, to: Spot, isFull: (teamId: string) => boolean): string | null => {
  if (to.kind !== 'team' || to.role !== 'titulaire' || !isFull(to.teamId)) return null
  if (sameSpot(from, to)) return null
  return 'Le trio de cette équipe est complet.'
}
