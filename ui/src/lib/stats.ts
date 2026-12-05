// Classements : contrôle des années de prison avant envoi (mêmes bornes que le bot), taux de réussite,
// ligne de la personne connectée, choix de la période, ce que compte chaque catégorie.

import type { StatsBoardView, StatsCategory, StatsCycle, StatsLine } from '@/api/types'

/** Maximum d'années de prison d'un wipe. */
export const JAIL_YEARS_MAX = 40

/** Valeur du paramètre `cycle` pour tous les temps. */
export const ALL_TIME = 'tout'

/** Ce que compte chaque catégorie. */
export const CATEGORY_HINTS: Record<StatsCategory, string> = {
  temps_de_jeu: 'Temps passé en jeu mesuré par le bot, compte Steam lié.',
  assiduite: 'Ops closes (hors annulées) où le membre a répondu Présent ou Retard.',
  defenses: 'Alertes raid rejointes avec « J’arrive », fausses alertes exclues.',
  reactivite: 'Délai médian entre l’alerte et « J’arrive » : le plus rapide en tête.',
  prison: 'Années de prison déclarées au wipe.',
  temps_steam:
    'Temps total du compte Steam, relevé chaque jour, quelle que soit la période : détails de jeu privés et comptes masqués exclus. Le temps mesuré par le bot reste celui des cycles.',
}

/** Libellés courts des onglets sur téléphone. */
export const CATEGORY_SHORT: Record<StatsCategory, string> = {
  temps_de_jeu: 'Jeu',
  assiduite: 'Ops',
  defenses: 'Défenses',
  reactivite: 'Réponse',
  prison: 'Prison',
  temps_steam: 'Steam',
}

/** Ce que compte une catégorie, avec le seuil du temps de réponse. */
export const categoryHint = (category: StatsCategory, minDefensesForSpeed: number): string =>
  category === 'reactivite'
    ? `${CATEGORY_HINTS.reactivite} À partir de ${minDefensesForSpeed} défenses.`
    : CATEGORY_HINTS[category]

/** Années saisies : entier de 0 à 40 (0 efface la déclaration). */
export const checkYears = (raw: string): { years: number } | { error: string } => {
  const text = raw.trim()
  const years = Number(text)
  if (text === '' || !Number.isInteger(years) || years < 0 || years > JAIL_YEARS_MAX) {
    return { error: `Indiquez entre 0 et ${JAIL_YEARS_MAX} ans de prison (le maximum d’un wipe).` }
  }
  return { years }
}

/** Part de réussites en pour cent, `null` sans aucun résultat. */
export const successRate = (won: number, lost: number): number | null =>
  won + lost === 0 ? null : Math.round((won * 100) / (won + lost))

export const myLine = (board: StatsBoardView, userId: string): StatsLine | undefined =>
  board.lines.find((line) => line.member.id === userId)

/** Choix de la période : cycles (en cours d'abord), puis tous les temps. */
export const periodOptions = (cycles: StatsCycle[]): { value: string; label: string }[] => [
  ...cycles.map((cycle) => ({ value: cycle.id, label: cycle.active ? `${cycle.label} (en cours)` : cycle.label })),
  { value: ALL_TIME, label: 'Tous les temps' },
]
