// Liste des membres : recherche, filtre d'inactivité (dernière session de jeu), comptes non liés.

import type { MemberRow } from '@/api/types'
import { isInactive } from '@/lib/clan'
import { matchesQuery } from '@/lib/text'

/** Seuils proposés pour le filtre d'inactivité, en jours. */
export const INACTIVITY_CHOICES = [3, 7, 14, 30] as const

export type MemberFilters = { q?: string | undefined; inactifs?: number | undefined; nonLies?: boolean | undefined }

export const filterMembers = (rows: readonly MemberRow[], filters: MemberFilters, now = Date.now()): MemberRow[] =>
  rows.filter(
    (row) =>
      (!filters.q || matchesQuery(filters.q, row.member.name, row.steam?.personaName)) &&
      (filters.inactifs === undefined || isInactive(row, filters.inactifs, now)) &&
      (!filters.nonLies || row.linked === false),
  )
