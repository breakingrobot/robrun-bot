// Annonce libre du staff : contrôle de la saisie avant envoi et aperçu (mêmes règles que le bot,
// src/modules/annonces/staff).

import type { StaffAnnonceInput, StaffMention } from '@/api/types'

/** Titre de l'embed (limite Discord). */
export const STAFF_TITLE_MAX = 256
/** Texte : limite du formulaire Discord, la même sur le site. */
export const STAFF_TEXT_MAX = 4000
const IMAGE_MAX = 1000
/** Titre + texte, en octets : la limite de l'embed telle que le bot la vérifie. */
const EMBED_BYTES = 6000

export const DEFAULT_COLOR = 0x58_65_f2

/** Couleurs proposées, comme `/annonces publier couleur:`. */
export const STAFF_COLORS = [
  { key: 'bleu', label: 'Bleu', value: DEFAULT_COLOR },
  { key: 'vert', label: 'Vert', value: 0x57_f2_87 },
  { key: 'jaune', label: 'Jaune', value: 0xfe_e7_5c },
  { key: 'orange', label: 'Orange', value: 0xe6_7e_22 },
  { key: 'rouge', label: 'Rouge', value: 0xed_42_45 },
  { key: 'violet', label: 'Violet', value: 0x9b_59_b6 },
  { key: 'rose', label: 'Rose', value: 0xeb_45_9e },
  { key: 'gris', label: 'Gris', value: 0x95_a5_a6 },
] as const

export const MENTION_LABELS: Record<StaffMention, string> = {
  aucune: 'Aucune (personne n’est notifié)',
  here: '@here (membres en ligne)',
  everyone: '@everyone (tout le serveur)',
  role: 'Un rôle',
}

/** Caractères au sens du bot : points de code, pas unités UTF-16. */
const charCount = (text: string): number => [...text].length
const byteCount = (text: string): number => new TextEncoder().encode(text).length

export type ColorCheck = { ok: true; value: number } | { ok: false; error: string }

/** Couleur saisie : un nom proposé ou `#RRGGBB` ; vide : bleu. */
export const parseColor = (raw: string): ColorCheck => {
  const value = raw.trim().toLowerCase()
  if (!value) return { ok: true, value: DEFAULT_COLOR }
  const named = STAFF_COLORS.find((color) => color.key === value || color.label.toLowerCase() === value)
  if (named) return { ok: true, value: named.value }
  const hex = value.startsWith('#') ? value.slice(1) : value
  if (/^[0-9a-f]{6}$/u.test(hex)) return { ok: true, value: Number.parseInt(hex, 16) }
  return { ok: false, error: 'Couleur inconnue : choisissez-en une proposée, ou un code comme #E67E22.' }
}

export const colorHex = (color: number): string => `#${color.toString(16).padStart(6, '0').toUpperCase()}`

// oxlint-disable-next-line no-control-regex -- refuse aussi les caractères de contrôle
const FORBIDDEN = /[\s\u0000-\u001F<>"]/u

const checkImage = (url: string): string | null => {
  if (!url) return null
  const host = url.startsWith('https://') ? (url.slice('https://'.length).split(/[/?#]/u)[0] ?? '') : ''
  if (!host || FORBIDDEN.test(url)) return 'Donnez une adresse qui commence par https:// (lien direct vers l’image).'
  if (charCount(url) > IMAGE_MAX) return `L’adresse de l’image tient en ${IMAGE_MAX} caractères au plus.`
  return null
}

const checkRequired = (value: string, max: number, what: string): string | null => {
  if (!value) return `${what} est obligatoire.`
  if (charCount(value) > max) return `${what} tient en ${max} caractères au plus.`
  return null
}

/** Saisie du formulaire (champs bruts). */
export type StaffDraft = StaffAnnonceInput

export type StaffErrors = Partial<Record<keyof StaffDraft, string>>

export type StaffCheck = { ok: true; value: StaffAnnonceInput } | { ok: false; errors: StaffErrors }

export const checkStaffDraft = (draft: StaffDraft): StaffCheck => {
  const value: StaffAnnonceInput = {
    ...draft,
    title: draft.title.trim(),
    text: draft.text.trim(),
    color: draft.color.trim(),
    imageUrl: draft.imageUrl.trim(),
    roleId: draft.mention === 'role' ? draft.roleId : null,
  }
  const color = parseColor(value.color)
  const candidates: [keyof StaffDraft, string | null][] = [
    ['channelId', value.channelId ? null : 'Choisissez le salon.'],
    ['title', checkRequired(value.title, STAFF_TITLE_MAX, 'Le titre')],
    ['text', checkRequired(value.text, STAFF_TEXT_MAX, 'Le texte')],
    ['color', color.ok ? null : color.error],
    ['imageUrl', checkImage(value.imageUrl)],
    ['roleId', value.mention === 'role' && !value.roleId ? 'Choisissez le rôle à mentionner.' : null],
  ]
  const errors: StaffErrors = Object.fromEntries(candidates.filter(([, error]) => error !== null))
  if (!errors.title && !errors.text && byteCount(value.title) + byteCount(value.text) > EMBED_BYTES) {
    errors.text =
      'L’annonce est trop longue pour Discord : raccourcissez le texte (un émoji ou une lettre accentuée compte pour plusieurs caractères).'
  }
  return Object.keys(errors).length > 0 ? { ok: false, errors } : { ok: true, value }
}

/** Le site n'affiche que les images hébergées par Discord (politique de sécurité du site). */
export const previewableImage = (url: string): boolean =>
  ['https://cdn.discordapp.com/', 'https://media.discordapp.net/'].some((prefix) => url.startsWith(prefix))
