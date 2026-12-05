// Page publique du clan : vérification de la saisie (mêmes règles que le bot, src/modules/page_publique),
// aperçu tel que le public le verra et découpage du texte en paragraphes (texte brut, jamais de HTML).

import type { PublicPage, PublicPageUpdate } from '@/api/types'

export const NAME_MAX = 60
export const TEXT_MAX = 2000
const URL_MAX = 300

const LOGO_HOSTS = ['https://cdn.discordapp.com/', 'https://media.discordapp.net/']
const INVITE_PREFIXES = ['https://discord.gg/', 'https://discord.com/invite/', 'https://discordapp.com/invite/']

// oxlint-disable-next-line no-control-regex -- refuse aussi les caractères de contrôle
const FORBIDDEN = /[\s\u0000-\u001F"'<>\\]/u

// Contrôles et marques bidirectionnelles (texte affiché à l'envers), comme le bot.
// oxlint-disable-next-line no-control-regex -- c'est justement ce qu'on refuse
const HIDDEN_NAME = /[\u0000-\u001F\u007F-\u009F\u200E\u200F\u202A-\u202E\u2066-\u2069]/u
// oxlint-disable-next-line no-control-regex -- retours à la ligne et tabulations permis dans le texte
const HIDDEN_TEXT = /[\u0000-\u0008\u000B\u000C\u000E-\u001F\u007F-\u009F\u200E\u200F\u202A-\u202E\u2066-\u2069]/u

const urlWithPrefix = (url: string, prefixes: string[]) =>
  url.length <= URL_MAX &&
  !FORBIDDEN.test(url) &&
  prefixes.some((prefix) => url.startsWith(prefix) && url.length > prefix.length)

export type Checked = { ok: true; value: PublicPageUpdate } | { ok: false; error: string }

export const checkPublicPage = (draft: PublicPageUpdate): Checked => {
  if (HIDDEN_NAME.test(draft.name) || HIDDEN_TEXT.test(draft.text)) {
    return { ok: false, error: 'Retirez les caractères invisibles ou de contrôle (copiés avec le texte, par exemple).' }
  }
  const value = {
    ...draft,
    name: draft.name.trim(),
    logoUrl: draft.logoUrl.trim(),
    text: draft.text.trim(),
    applyUrl: draft.applyUrl.trim(),
  }
  if ([...value.name].length > NAME_MAX) return { ok: false, error: `Le nom tient en ${NAME_MAX} caractères au plus.` }
  if ([...value.text].length > TEXT_MAX) {
    return { ok: false, error: `Le texte tient en ${TEXT_MAX} caractères au plus.` }
  }
  if (value.logoUrl && !urlWithPrefix(value.logoUrl, LOGO_HOSTS)) {
    return {
      ok: false,
      error:
        'Le logo doit être une image hébergée par Discord (lien https://cdn.discordapp.com/… ou https://media.discordapp.net/…).',
    }
  }
  if (value.applyUrl && !urlWithPrefix(value.applyUrl, INVITE_PREFIXES)) {
    return { ok: false, error: 'Le lien « Postuler » doit être une invitation Discord (https://discord.gg/…).' }
  }
  return { ok: true, value }
}

/** Paragraphes du texte : séparés par une ligne vide, retours à la ligne gardés à l'intérieur. */
export const paragraphs = (text: string | null): string[] =>
  (text ?? '')
    .split(/\n\s*\n/u)
    .map((part) => part.trim())
    .filter(Boolean)

/** Aperçu de la page publique d'après la saisie en cours (valeurs du serveur par défaut). */
export const previewOf = (
  settings: PublicPageUpdate & { guildName: string; guildIconUrl: string | null; headcount: number },
): PublicPage => ({
  name: settings.name.trim() || settings.guildName,
  logoUrl: settings.logoUrl.trim() || settings.guildIconUrl,
  text: settings.text.trim() || null,
  headcount: settings.showHeadcount ? settings.headcount : null,
  applyUrl: settings.applyUrl.trim() || null,
})
