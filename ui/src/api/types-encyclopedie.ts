/**
 * Contrat de l'API (suite de `types.ts`, mêmes conventions) : encyclopédie.
 *
 * GET    /api/guilds/:g/encyclopedie                         → EncyclopediePage (`encyclopedie.consulter`)
 * POST   /api/guilds/:g/encyclopedie/fiches  FicheInput      → FicheView (`encyclopedie.modifier`, membre du clan)
 * PUT    /api/guilds/:g/encyclopedie/fiches/:id  FicheInput  → FicheView (idem)
 * DELETE /api/guilds/:g/encyclopedie/fiches/:id              → 204 (idem)
 * PUT    /api/guilds/:g/encyclopedie/bareme  BaremeInput     → BaremeView (idem)
 */

import type { MemberRef } from './types'

export type FicheKind = 'objet' | 'troc' | 'braquage' | 'cle' | 'carte'

/** Une fiche ; ce qui n'est pas connu vaut `null`. */
export type FicheView = {
  id: string
  kind: FicheKind
  name: string
  /** Prix de revente de base (objet, notoriété 1) ou butin (braquage), en $. */
  price: number | null
  /** Braquage : temps pour tout ouvrir. */
  durationSeconds: number | null
  material: string[]
  /** Troc : ce que Lenny demande. */
  gives: string | null
  /** Carte : lien. */
  url: string | null
  notes: string | null
  source: string | null
  /** Jour de vérification, AAAA-MM-JJ. */
  checkedOn: string
  /** `null` : fiche de départ, jamais corrigée. */
  updatedBy: MemberRef | null
  updatedAt: string
}

export type BaremeView = {
  /** Multiplicateurs de revente des objets volés, notoriété 1 à 5, en %. */
  stolenPercent: number[]
  cargoPercent: number[]
  launderingPerHour: number
  /** Défense retirée par un décodeur I, II, III ; ajoutée par un fusible I, II, III. */
  decoders: number[]
  fuses: number[]
  decoderSeconds: number
  /** Règle de prison du cycle (non modifiable ici). */
  jailYearCost: number
  jailYearsMax: number
  checkedOn: string
  updatedBy: MemberRef | null
  updatedAt: string
}

export type EncyclopediePage = {
  fiches: FicheView[]
  bareme: BaremeView
  canEdit: boolean
  /** `op.creer` : « Lancer en op » sur un braquage. */
  canLaunchOp: boolean
}

export type FicheInput = {
  kind: FicheKind
  name: string
  price?: number | null
  durationSeconds?: number | null
  material: string[]
  gives?: string | null
  url?: string | null
  notes?: string | null
  source?: string | null
}

export type BaremeInput = {
  stolenPercent: number[]
  cargoPercent: number[]
  launderingPerHour: number
  decoders: number[]
  fuses: number[]
  decoderSeconds: number
}
