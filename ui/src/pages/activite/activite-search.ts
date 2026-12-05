/** Périodes proposées pour la carte de chaleur, en jours (28 par défaut, comme le bot). */
export const PERIODS = [7, 14, 28, 90] as const

export type ActiviteSearch = { jours?: (typeof PERIODS)[number] }
