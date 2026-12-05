import type { CibleStatus } from '@/api/types'

/** Galerie : fiche ouverte, archives du wipe, filtre de statut. */
export type CiblesSearch = { cible?: string; etat?: 'archives'; statut?: CibleStatus }

export const ETATS = ['archives'] as const
