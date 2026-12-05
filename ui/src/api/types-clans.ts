/**
 * Contrat de l'API (suite de `types.ts`, mêmes conventions) : clans adverses.
 *
 * GET    /api/guilds/:g/clans                                    → ClanBoard (`clan.voir`)
 * POST   /api/guilds/:g/clans  ClanInput                         → ClanView (`clan.gerer` ; statut ≠ neutre : `clan.statut`)
 * GET    /api/guilds/:g/clans/:clan                              → ClanDetailView (`clan.voir`)
 * PUT    /api/guilds/:g/clans/:clan  ClanEdit                    → ClanView (`clan.gerer`)
 * PUT    /api/guilds/:g/clans/:clan/statut  ClanStatusInput      → ClanView (`clan.statut`)
 * DELETE /api/guilds/:g/clans/:clan                              → 204 (`clan.statut`)
 * POST   /api/guilds/:g/clans/:clan/notes  ClanNoteInput         → ClanNoteView (`clan.gerer`)
 * DELETE /api/guilds/:g/clans/:clan/notes/:note                  → 204 (`clan.gerer`)
 * POST   /api/guilds/:g/clans/:clan/affrontements  ClanClashInput → ClanClashView (`clan.gerer`)
 * DELETE /api/guilds/:g/clans/:clan/affrontements/:clash         → 204 (`clan.gerer`, saisies du staff seulement)
 *
 * Toute écriture exige aussi le rôle membre du clan (422 sinon).
 */

import type { MemberRef } from './types'

export type ClanStatus = 'allie' | 'treve' | 'neutre' | 'hostile'

export type ClanOutcome = 'victoire' | 'defaite' | 'nul'

/** Saisi par le staff, alerte raid close ou op close qui nomme le clan. */
export type ClanClashSource = 'manuel' | 'alerte' | 'op'

export type ClanTally = { victories: number; defeats: number; draws: number }

export type ClanView = {
  id: string
  name: string
  /** Sans crochets ; `null` : pas de tag connu. */
  tag: string | null
  status: ClanStatus
  statusChangedAt: string
  createdBy: MemberRef
  createdAt: string
  updatedBy: MemberRef
  updatedAt: string
}

export type ClanSummaryView = {
  id: string
  name: string
  tag: string | null
  status: ClanStatus
  statusChangedAt: string
  tally: ClanTally
  lastClashAt: string | null
  /** Notes du staff. */
  notes: number
}

export type ClanBoard = {
  /** Par nom. */
  clans: ClanSummaryView[]
  /** `clan.gerer` : ajouter, modifier, noter. */
  canManage: boolean
  /** `clan.statut` : statut et suppression. */
  canSetStatus: boolean
}

export type ClanNoteView = { id: string; body: string; author: MemberRef; createdAt: string }

export type ClanClashView = {
  source: ClanClashSource
  /** Saisie (retirable), alerte ou op d'origine. */
  sourceId: string
  at: string
  outcome: ClanOutcome | null
  title: string
  /** Clan attaquant, résultat de l'op, précision saisie. */
  note: string | null
}

export type ClanDetailView = {
  clan: ClanView
  /** La plus récente d'abord. */
  notes: ClanNoteView[]
  /** Le plus récent d'abord. */
  clashes: ClanClashView[]
  tally: ClanTally
  canManage: boolean
  canSetStatus: boolean
}

export type ClanInput = { name: string; tag?: string | null; status?: ClanStatus | null }

export type ClanEdit = { name: string; tag?: string | null }

export type ClanStatusInput = { status: ClanStatus }

export type ClanNoteInput = { body: string }

export type ClanClashInput = {
  outcome: ClanOutcome
  /** `YYYY-MM-DD`, heure de Paris ; absent : maintenant. */
  date?: string | null
  /** `HH:MM` ; absent : midi si la date est donnée. */
  time?: string | null
  note?: string | null
}
