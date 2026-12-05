// Requêtes du clan (suite de `queries.ts`) : accueil en direct, cycles, équipes, membres, carte de chaleur.

import { keepPreviousData, queryOptions, useMutation, useQueryClient } from '@tanstack/react-query'
import type { QueryClient } from '@tanstack/react-query'
import { toast } from 'sonner'

import { useUndoableAction } from '@/hooks/use-undoable-action'

import { api, errorMessage } from './client'
import { g, useGuildMutation } from './queries'
import type {
  Board,
  CycleDetail,
  CycleOpen,
  CycleSummary,
  Cycles,
  Goal,
  Heatmap,
  Home,
  Members,
  MemberSheet,
  TeamInput,
  TeamJoin,
  Vote,
} from './types'

const id = encodeURIComponent

export const homeQuery = (guildId: string) =>
  queryOptions({
    queryKey: ['guild', guildId, 'accueil'],
    queryFn: ({ signal }) => api<Home>('GET', `${g(guildId)}/accueil`, { signal }),
    // Steam est relu toutes les minutes par le bot : l'accueil suit sans attendre le direct.
    refetchInterval: 60_000,
  })

export const cyclesQuery = (guildId: string, page: number) =>
  queryOptions({
    queryKey: ['guild', guildId, 'cycles', 'list', page],
    queryFn: ({ signal }) => api<Cycles>('GET', `${g(guildId)}/cycles`, { query: { page }, signal }),
    placeholderData: keepPreviousData,
  })

export const cycleQuery = (guildId: string, cycleId: string) =>
  queryOptions({
    queryKey: ['guild', guildId, 'cycles', 'detail', cycleId],
    queryFn: ({ signal }) => api<CycleDetail>('GET', `${g(guildId)}/cycles/${id(cycleId)}`, { signal }),
  })

export const boardQuery = (guildId: string, cycleId: string) =>
  queryOptions({
    queryKey: ['guild', guildId, 'equipes', cycleId],
    queryFn: ({ signal }) => api<Board>('GET', `${g(guildId)}/cycles/${id(cycleId)}/equipes`, { signal }),
  })

export const membersQuery = (guildId: string) =>
  queryOptions({
    queryKey: ['guild', guildId, 'membres', 'list'],
    queryFn: ({ signal }) => api<Members>('GET', `${g(guildId)}/membres`, { signal }),
  })

export const memberSheetQuery = (guildId: string, userId: string) =>
  queryOptions({
    queryKey: ['guild', guildId, 'membres', 'fiche', userId],
    queryFn: ({ signal }) => api<MemberSheet>('GET', `${g(guildId)}/membres/${id(userId)}`, { signal }),
  })

export const heatmapQuery = (guildId: string, days: number) =>
  queryOptions({
    queryKey: ['guild', guildId, 'activite', days],
    queryFn: ({ signal }) => api<Heatmap>('GET', `${g(guildId)}/carte-chaleur`, { query: { jours: days }, signal }),
    placeholderData: keepPreviousData,
  })

/** Adresse de la connexion Steam (hors API) : lie le compte de la personne connectée. */
export const steamLinkHref = (guildId: string) => `/auth/steam?serveur=${id(guildId)}`

// ---------------------------------------------------------------------------
// Cycles

export const useOpenCycle = (guildId: string) =>
  useGuildMutation(
    guildId,
    (body: CycleOpen) => api<CycleSummary>('POST', `${g(guildId)}/cycles`, { body }),
    (cycle) => `Cycle ouvert sur ${cycle.serverName ?? cycle.serverId}.`,
    [['cycles'], ['accueil']],
  )

export const useSetWipe = (guildId: string) =>
  useGuildMutation(
    guildId,
    ({ cycleId, wipeAt }: { cycleId: string; wipeAt: string }) =>
      api<CycleSummary>('PUT', `${g(guildId)}/cycles/${id(cycleId)}/wipe`, { body: { wipeAt } }),
    'Wipe corrigé.',
    [['cycles'], ['accueil']],
  )

export const useCloseCycle = (guildId: string) =>
  useGuildMutation(
    guildId,
    (cycleId: string) => api<CycleSummary>('POST', `${g(guildId)}/cycles/${id(cycleId)}/cloture`),
    'Cycle clos.',
    [['cycles'], ['accueil'], ['equipes']],
  )

export const useSetGoal = (guildId: string) =>
  useGuildMutation(
    guildId,
    ({ day, text }: { day: number; text: string }) =>
      api<Goal[]>('PUT', `${g(guildId)}/objectifs/${day}`, { body: { text } }),
    (_goals, { day, text }) =>
      text.trim() ? `Objectif du jour ${day} enregistré.` : `Objectif du jour ${day} retiré.`,
    [['cycles']],
  )

export const usePropose = (guildId: string) =>
  useGuildMutation(
    guildId,
    (body: { serverId: string; serverName?: string | null }) =>
      api<Vote>('POST', `${g(guildId)}/propositions`, { body }),
    'Serveur proposé.',
    [['cycles', 'list']],
  )

export const useVote = (guildId: string) =>
  useGuildMutation(
    guildId,
    (proposalId: string) => api<Vote>('PUT', `${g(guildId)}/propositions/${id(proposalId)}/vote`),
    'Vote enregistré.',
    [['cycles', 'list']],
  )

// ---------------------------------------------------------------------------
// Équipes : chaque écriture renvoie le tableau à jour, posé tel quel dans le cache.

export type BoardAction =
  | { kind: 'create'; body: TeamInput }
  | { kind: 'edit'; teamId: string; body: TeamInput }
  | { kind: 'delete'; teamId: string }
  | { kind: 'join'; teamId: string; body: TeamJoin }
  | { kind: 'leave'; teamId: string; userId: string }
  | { kind: 'captain'; teamId: string; userId: string }
  | { kind: 'reserve-join'; userId?: string }
  | { kind: 'reserve-leave'; userId: string }
  | { kind: 'autofill' }

/** Requête d'une action sur le tableau des équipes du cycle `cycleId`. */
export const boardRequest = (guildId: string, cycleId: string, action: BoardAction) => {
  const cycle = `${g(guildId)}/cycles/${id(cycleId)}`
  const team = (teamId: string) => `${g(guildId)}/equipes/${id(teamId)}`
  switch (action.kind) {
    case 'create': {
      return api<Board>('POST', `${cycle}/equipes`, { body: action.body })
    }
    case 'edit': {
      return api<Board>('PATCH', team(action.teamId), { body: action.body })
    }
    case 'delete': {
      return api<Board>('DELETE', team(action.teamId))
    }
    case 'join': {
      return api<Board>('POST', `${team(action.teamId)}/membres`, { body: action.body })
    }
    case 'leave': {
      return api<Board>('DELETE', `${team(action.teamId)}/membres/${id(action.userId)}`)
    }
    case 'captain': {
      return api<Board>('PUT', `${team(action.teamId)}/capitaine`, { body: { userId: action.userId } })
    }
    case 'reserve-join': {
      return api<Board>('POST', `${cycle}/reserve`, { body: { userId: action.userId ?? null } })
    }
    case 'reserve-leave': {
      return api<Board>('DELETE', `${cycle}/reserve/${id(action.userId)}`)
    }
    case 'autofill': {
      return api<Board>('POST', `${cycle}/completion`)
    }
  }
}

const BOARD_MESSAGES: Record<BoardAction['kind'], string> = {
  create: 'Équipe fondée.',
  edit: 'Équipe modifiée.',
  delete: 'Équipe supprimée.',
  join: 'Inscription enregistrée.',
  leave: 'Place libérée.',
  captain: 'Capitaine nommé.',
  'reserve-join': 'Inscrit à la réserve.',
  'reserve-leave': 'Retiré de la réserve.',
  autofill: 'Équipes complétées avec la réserve.',
}

/** Ce qu'une écriture sur les équipes touche autour du tableau. */
export const refreshAround = (client: QueryClient, guildId: string) =>
  Promise.all(
    [['accueil'], ['membres'], ['cycles', 'detail']].map((domain) =>
      client.invalidateQueries({ queryKey: ['guild', guildId, ...domain] }),
    ),
  )

export const useBoardAction = (guildId: string, cycleId: string) => {
  const client = useQueryClient()
  return useMutation({
    mutationFn: (action: BoardAction) => boardRequest(guildId, cycleId, action),
    onSuccess: async (board, action) => {
      client.setQueryData(boardQuery(guildId, cycleId).queryKey, board)
      toast.success(BOARD_MESSAGES[action.kind])
      await refreshAround(client, guildId)
    },
    onError: (error) => {
      toast.error(errorMessage(error))
    },
  })
}

/** Reconduit une équipe dans un autre cycle en cours : le tableau renvoyé est celui du cycle visé. */
export const useRenewTeam = (guildId: string) => {
  const client = useQueryClient()
  return useMutation({
    mutationFn: ({ teamId, cycleId }: { teamId: string; cycleId: string }) =>
      api<Board>('POST', `${g(guildId)}/equipes/${id(teamId)}/reconduction`, { body: { cycleId } }),
    onSuccess: async (board) => {
      client.setQueryData(boardQuery(guildId, board.cycle.id).queryKey, board)
      toast.success('Équipe reconduite.')
      await refreshAround(client, guildId)
    },
    onError: (error) => {
      toast.error(errorMessage(error))
    },
  })
}

// ---------------------------------------------------------------------------
// Membres et comptes Steam : chaque écriture renvoie la fiche à jour.

const useSheetMutation = <TVars>(
  guildId: string,
  userId: string,
  run: (vars: TVars) => Promise<MemberSheet>,
  success: (vars: TVars) => string,
) => {
  const client = useQueryClient()
  return useMutation({
    mutationFn: run,
    onSuccess: async (sheet, vars) => {
      client.setQueryData(memberSheetQuery(guildId, userId).queryKey, sheet)
      toast.success(success(vars))
      await client.invalidateQueries({ queryKey: ['guild', guildId, 'membres', 'list'] })
    },
    onError: (error) => {
      toast.error(errorMessage(error))
    },
  })
}

export const useSetSlot = (guildId: string, userId: string) =>
  useSheetMutation(
    guildId,
    userId,
    (slot: string) => api<MemberSheet>('PUT', `${g(guildId)}/membres/${id(userId)}/creneau`, { body: { slot } }),
    (slot) => (slot.trim() ? 'Créneau enregistré.' : 'Créneau retiré.'),
  )

export const useSetSteamHidden = (guildId: string, userId: string) =>
  useSheetMutation(
    guildId,
    userId,
    (hidden: boolean) => api<MemberSheet>('PATCH', `${g(guildId)}/membres/${id(userId)}/steam`, { body: { hidden } }),
    (hidden) => (hidden ? 'Compte masqué aux autres membres.' : 'Compte visible des membres.'),
  )

export const useLinkSteamFor = (guildId: string, userId: string) =>
  useSheetMutation(
    guildId,
    userId,
    (profile: string) => api<MemberSheet>('PUT', `${g(guildId)}/membres/${id(userId)}/steam`, { body: { profile } }),
    () => 'Compte Steam lié.',
  )

/** Délie un compte Steam avec « Annuler » (6 s) : le temps de jeu enregistré est effacé à la validation. */
export const useUndoableUnlinkSteam = (guildId: string, userId: string) => {
  const client = useQueryClient()
  const run = useUndoableAction()
  const key = memberSheetQuery(guildId, userId).queryKey
  return () =>
    run({
      key: `steam:${userId}`,
      message: 'Compte Steam délié',
      hide: () => {
        const before = client.getQueryData(key)
        if (before) client.setQueryData(key, { ...before, linked: false, steam: null, presence: null })
        return () => client.setQueryData(key, before)
      },
      commit: ({ keepalive }) => api<void>('DELETE', `${g(guildId)}/membres/${id(userId)}/steam`, { keepalive }),
      onCommitted: () => void client.invalidateQueries({ queryKey: ['guild', guildId, 'membres'] }),
    })
}
