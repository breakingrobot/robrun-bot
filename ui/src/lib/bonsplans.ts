// Bons plans : contrôle d'une proposition avant envoi (mêmes bornes que le bot), filtre par catégorie et recherche.

import type { BonPlanCategory, BonPlanCreate, BonPlanView } from '@/api/types'
import { fold } from '@/lib/text'

export const TITLE_MIN = 3
export const TITLE_MAX = 80
export const BODY_MIN = 10
export const BODY_MAX = 1000
export const LINK_MAX = 300
export const REASON_MAX = 200

export type PlanDraft = { title: string; body: string; category: BonPlanCategory | null; link: string }

const length = (text: string) => [...text].length

/** Proposition saisie → corps de la requête, ou le message à montrer. */
export const checkDraft = (draft: PlanDraft): { ok: true; value: BonPlanCreate } | { ok: false; error: string } => {
  const title = draft.title.trim()
  if (length(title) < TITLE_MIN || length(title) > TITLE_MAX) {
    return { ok: false, error: `Le titre tient en ${TITLE_MIN} à ${TITLE_MAX} caractères.` }
  }
  const body = draft.body.trim()
  if (length(body) < BODY_MIN || length(body) > BODY_MAX) {
    return { ok: false, error: `Le texte tient en ${BODY_MIN} à ${BODY_MAX} caractères : décrivez le bon plan.` }
  }
  if (draft.category === null) return { ok: false, error: 'Choisissez une catégorie.' }
  const link = draft.link.trim()
  if (link !== '') {
    if (!/^https:\/\/[^/\s]\S*$/u.test(link)) {
      return { ok: false, error: 'Le lien commence par https:// (capture, vidéo, page d’un site).' }
    }
    if (length(link) > LINK_MAX) return { ok: false, error: `Le lien tient en ${LINK_MAX} caractères.` }
  }
  return { ok: true, value: { title, body, category: draft.category, link: link === '' ? null : link } }
}

/** Bons plans d'une catégorie (`null` : toutes) dont le titre ou le texte contient la recherche. */
export const filterPlans = (plans: BonPlanView[], category: BonPlanCategory | null, search: string): BonPlanView[] => {
  const needle = fold(search.trim())
  return plans.filter(
    (plan) =>
      (category === null || plan.category === category) &&
      (needle === '' || fold(`${plan.title} ${plan.body}`).includes(needle)),
  )
}
