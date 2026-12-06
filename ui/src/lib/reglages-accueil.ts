// Réglages de l'accueil : vérification de la saisie (mêmes règles que le bot, src/modules/accueil)
// et aperçu des messages de bienvenue et de départ tels que Discord les montrera.

import type { Outcome } from '@/api/queries'
import type { WelcomeChannel, WelcomeSettings, WelcomeUpdate } from '@/api/types'

export const TEXT_MAX = 1000
const URL_MAX = 300

/** Hôtes d'images que le site a le droit de charger (politique de sécurité du contenu). */
const SHOWN_HOSTS = ['https://cdn.discordapp.com/', 'https://media.discordapp.net/']

// oxlint-disable-next-line no-control-regex -- refuse aussi les caractères de contrôle
const FORBIDDEN_URL = /[\s\u0000-\u001F"'<>\\]/u
// Contrôles et marques bidirectionnelles (texte affiché à l'envers) ; retours à la ligne et tabulations permis.
// oxlint-disable-next-line no-control-regex -- c'est justement ce qu'on refuse
const HIDDEN_TEXT = /[\u0000-\u0008\u000B\u000C\u000E-\u001F\u007F-\u009F‎‏‪-‮⁦-⁩]/u

/** Rang en toutes lettres : « 1er », « 2e », « 12e ». */
export const ordinal = (n: number): string => (n === 1 ? '1er' : `${n}e`)

export type WelcomePreview = {
  /** Salon de bienvenue ; `null` : pas de message de bienvenue. */
  channel: string | null
  title: string
  greeting: string
  text: string
  links: { label: string; channel: string }[]
  rank: string | null
  /** `shown` : image hébergée par Discord, affichable sur le site. */
  image: { url: string; shown: boolean } | null
  footer: string
  /** Message de départ et son salon ; `null` : aucun message. */
  goodbye: { text: string; channel: string } | null
}

const channelName = (channels: WelcomeChannel[], id: string): string =>
  `#${channels.find((channel) => channel.id === id)?.name ?? 'salon supprimé'}`

/** Aperçu d'après la saisie en cours, pour un arrivant nommé `name`. */
export const welcomePreview = (settings: WelcomeSettings, name: string): WelcomePreview => {
  const named = (id: string) => (id ? channelName(settings.channels, id) : null)
  const links = (
    [
      ['📜 Règlement', settings.rulesChannelId],
      ['📝 Candidatures', settings.applyChannelId],
      ['💬 Discussion', settings.generalChannelId],
    ] as const
  ).flatMap(([label, id]) => (id ? [{ label, channel: channelName(settings.channels, id) }] : []))
  const imageUrl = settings.imageUrl.trim()
  const goodbyeChannel = settings.leaveEnabled ? named(settings.leaveChannelId || settings.channelId) : null
  const count = settings.memberCount
  return {
    channel: named(settings.channelId),
    title: `👋 Bienvenue ${name} !`,
    greeting: `@${name}, bienvenue sur ${settings.guildName} !`,
    text: settings.text.trim() || settings.defaultText,
    links,
    rank: count === null ? null : `Tu es le ${ordinal(count)} membre 🎉`,
    image: imageUrl ? { url: imageUrl, shown: SHOWN_HOSTS.some((host) => imageUrl.startsWith(host)) } : null,
    footer: count === null ? settings.guildName : `${settings.guildName} · Membre n°${count}`,
    goodbye: goodbyeChannel ? { text: `👋 ${name} a quitté le serveur.`, channel: goodbyeChannel } : null,
  }
}

export type Checked = { ok: true; value: WelcomeUpdate } | { ok: false; error: string }

/** Lien https avec un hôte écrit (l'analyseur d'URL tolère `https:///a.png`), comme le bot. */
const httpsUrl = (url: string) => {
  if (url.length > URL_MAX || FORBIDDEN_URL.test(url) || !url.startsWith('https://')) return false
  if (/^[/\\?#]/u.test(url.slice('https://'.length))) return false
  try {
    const parsed = new URL(url)
    return parsed.protocol === 'https:' && parsed.hostname !== ''
  } catch {
    return false
  }
}

/** Vérifie la saisie et ne garde que les champs envoyés au bot. */
export const checkWelcome = (draft: WelcomeUpdate): Checked => {
  if (HIDDEN_TEXT.test(draft.text)) {
    return {
      ok: false,
      error: 'Retirez les caractères invisibles ou de contrôle du texte (copiés avec lui, par exemple).',
    }
  }
  const text = draft.text.trim()
  if ([...text].length > TEXT_MAX) return { ok: false, error: `Le texte tient en ${TEXT_MAX} caractères au plus.` }
  const imageUrl = draft.imageUrl.trim()
  if (imageUrl && !httpsUrl(imageUrl)) {
    return { ok: false, error: `L’image doit être un lien https://… vers une image (${URL_MAX} caractères au plus).` }
  }
  return {
    ok: true,
    value: {
      channelId: draft.channelId,
      text,
      imageUrl,
      rulesChannelId: draft.rulesChannelId,
      applyChannelId: draft.applyChannelId,
      generalChannelId: draft.generalChannelId,
      leaveChannelId: draft.leaveChannelId,
      leaveEnabled: draft.leaveEnabled,
    },
  }
}

/** Message après l'enregistrement : les réglages sont gardés même si le bot ne peut pas encore publier. */
export const savedWelcomeMessage = (result: WelcomeSettings): Outcome =>
  result.postProblems.length === 0
    ? 'Réglages de l’accueil enregistrés.'
    : { warning: `Réglages de l’accueil enregistrés, mais : ${result.postProblems.join(' ')}` }
