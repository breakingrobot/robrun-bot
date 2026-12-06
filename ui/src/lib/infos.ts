// Panneaux d'information : vérification de la saisie (mêmes règles que le bot, src/modules/infos) et aperçu du
// panneau tel qu'il paraît sur Discord (textes par défaut si un champ est vide, recrutement fermé).

import type { Outcome } from '@/api/queries'
import type { InfoKind, InfoPanel, InfoPanels, InfoPanelUpdate } from '@/api/types'

export const TITLE_MAX = 200
export const BODY_MAX = 4000
export const FOOTER_MAX = 300
const IMAGE_MAX = 300

export const CLOSED_TITLE = '🔒 Recrutement fermé'
const CLOSED_BODY = 'Le clan ne recrute pas pour le moment. Repasse plus tard : ce message change dès la réouverture.'

// Contrôles et marques bidirectionnelles (texte affiché à l'envers), comme le bot.
// oxlint-disable-next-line no-control-regex -- c'est justement ce qu'on refuse
const HIDDEN_LINE = /[\u0000-\u001F\u007F-\u009F‎‏‪-‮⁦-⁩]/u
// oxlint-disable-next-line no-control-regex -- retours à la ligne et tabulations permis dans le texte
const HIDDEN_TEXT = /[\u0000-\u0008\u000B\u000C\u000E-\u001F\u007F-\u009F‎‏‪-‮⁦-⁩]/u
// oxlint-disable-next-line no-control-regex -- refuse aussi les caractères de contrôle
const FORBIDDEN_URL = /[\s\u0000-\u001F"'<>\\]/u

const length = (text: string) => [...text].length

const imageOk = (url: string) => {
  const rest = url.startsWith('https://') ? url.slice('https://'.length) : ''
  return length(url) <= IMAGE_MAX && !FORBIDDEN_URL.test(url) && rest !== '' && !rest.startsWith('/')
}

export type Checked = { ok: true; value: InfoPanelUpdate } | { ok: false; error: string }

/** Vérifie la saisie ; le pied de page n'existe que sous le règlement, l'état que pour le recrutement. */
export const checkInfoPanel = (kind: InfoKind, draft: InfoPanelUpdate): Checked => {
  if ([draft.title, draft.footer, draft.imageUrl].some((t) => HIDDEN_LINE.test(t)) || HIDDEN_TEXT.test(draft.body)) {
    return { ok: false, error: 'Retirez les caractères invisibles ou de contrôle (copiés avec le texte, par exemple).' }
  }
  const value: InfoPanelUpdate = {
    title: draft.title.trim(),
    body: draft.body.trim(),
    imageUrl: draft.imageUrl.trim(),
    footer: kind === 'reglement' ? draft.footer.trim() : '',
    open: kind !== 'recrutement' || draft.open,
  }
  if (length(value.title) > TITLE_MAX) return { ok: false, error: `Le titre tient en ${TITLE_MAX} caractères au plus.` }
  if (length(value.body) > BODY_MAX) return { ok: false, error: `Le texte tient en ${BODY_MAX} caractères au plus.` }
  if (length(value.footer) > FOOTER_MAX) {
    return { ok: false, error: `Le pied de page tient en ${FOOTER_MAX} caractères au plus.` }
  }
  if (value.imageUrl && !imageOk(value.imageUrl)) {
    return { ok: false, error: `L'image est un lien https:// vers une image (${IMAGE_MAX} caractères au plus).` }
  }
  return { ok: true, value }
}

export type Shown = { title: string; body: string; footer: string | null; button: string | null }

/** Panneau tel qu'il paraît sur Discord d'après la saisie en cours. */
export const shownPanel = (panel: InfoPanel, draft: InfoPanelUpdate): Shown => {
  if (panel.kind === 'recrutement' && !draft.open) {
    return { title: CLOSED_TITLE, body: CLOSED_BODY, footer: null, button: null }
  }
  const footer = panel.kind === 'reglement' ? draft.footer.trim() || panel.defaultFooter : null
  const button = { reglement: '✅ J’accepte', aide: '🎫 Ouvrir un ticket', recrutement: '📝 Candidater (MP au bot)' }
  return {
    title: draft.title.trim() || panel.defaultTitle,
    body: draft.body.trim() || panel.defaultBody,
    footer,
    button: button[panel.kind],
  }
}

/** Message après l'enregistrement : le texte est gardé même si le bot n'a pas pu publier le panneau. */
export const savedMessage = (result: InfoPanels, kind: InfoKind): Outcome => {
  const panel = result.panels.find((candidate) => candidate.kind === kind)
  if (!panel?.publishProblem) return 'Panneau enregistré : il se met à jour sur Discord.'
  const state = panel.published ? 'pas à jour' : 'non publié'
  return { warning: `Panneau enregistré, mais ${state} sur Discord : ${panel.publishProblem}` }
}

/** État d'un panneau que le bot ne peut pas publier : message en place mais ancien, ou absent. */
export const blockedLabel = (panel: InfoPanel) => (panel.published ? 'Panneau pas à jour.' : 'Panneau non publié.')
