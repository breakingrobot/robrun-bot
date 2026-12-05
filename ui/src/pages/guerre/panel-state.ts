/** Données d'un encadré : `null` sans le droit (encadré masqué), sinon chargement, erreur ou données. */
export type PanelState<T> = T | 'loading' | 'error' | null
