import { describe, expect, it } from 'vitest'

import {
  checkStaffDraft,
  colorHex,
  DEFAULT_COLOR,
  parseColor,
  previewableImage,
  STAFF_TEXT_MAX,
  STAFF_TITLE_MAX,
} from '@/lib/annonces-staff'
import type { StaffDraft } from '@/lib/annonces-staff'

const DRAFT: StaffDraft = {
  channelId: '500',
  title: '  Op ce soir ',
  text: ' Rendez-vous **21 h**. ',
  color: '',
  imageUrl: '',
  mention: 'aucune',
  roleId: null,
}

describe('parseColor', () => {
  it('accepte un nom proposé ou un code hexadécimal, comme le bot', () => {
    expect(parseColor('')).toStrictEqual({ ok: true, value: DEFAULT_COLOR })
    expect(parseColor(' Rouge ')).toStrictEqual({ ok: true, value: 0xed_42_45 })
    expect(parseColor('#e67e22')).toStrictEqual({ ok: true, value: 0xe6_7e_22 })
    expect(parseColor('ff00aa')).toStrictEqual({ ok: true, value: 0xff_00_aa })
    for (const wrong of ['#12345', 'fuchsia', '#GGGGGG', '+12345']) expect(parseColor(wrong).ok).toBe(false)
    expect(colorHex(0xe6_7e_22)).toBe('#E67E22')
  })
})

describe('checkStaffDraft', () => {
  it('retire les espaces de bord et prépare la requête', () => {
    expect(checkStaffDraft(DRAFT)).toStrictEqual({
      ok: true,
      value: { ...DRAFT, title: 'Op ce soir', text: 'Rendez-vous **21 h**.' },
    })
  })

  it('dit quoi corriger, champ par champ', () => {
    const checked = checkStaffDraft({
      ...DRAFT,
      channelId: '',
      title: ' ',
      text: 'x'.repeat(STAFF_TEXT_MAX + 1),
      color: 'fuchsia',
      imageUrl: 'http://exemple.fr/a.png',
      mention: 'role',
    })
    expect(checked.ok).toBe(false)
    if (checked.ok) return
    expect(checked.errors).toStrictEqual({
      channelId: 'Choisissez le salon.',
      title: 'Le titre est obligatoire.',
      text: `Le texte tient en ${STAFF_TEXT_MAX} caractères au plus.`,
      color: 'Couleur inconnue : choisissez-en une proposée, ou un code comme #E67E22.',
      imageUrl: 'Donnez une adresse qui commence par https:// (lien direct vers l’image).',
      roleId: 'Choisissez le rôle à mentionner.',
    })
  })

  it('compte comme Discord : caractères pour chaque champ, octets pour le total', () => {
    expect(checkStaffDraft({ ...DRAFT, title: 'é'.repeat(STAFF_TITLE_MAX) }).ok).toBe(true)
    expect(checkStaffDraft({ ...DRAFT, title: 'x'.repeat(STAFF_TITLE_MAX + 1) }).ok).toBe(false)
    const emojis = checkStaffDraft({ ...DRAFT, text: '🛡'.repeat(STAFF_TEXT_MAX) })
    expect(emojis.ok ? null : emojis.errors.text).toMatch(/trop longue/u)
  })
})

describe('previewableImage', () => {
  it('n’affiche que les images hébergées par Discord (les autres restent un lien)', () => {
    expect(previewableImage('https://cdn.discordapp.com/attachments/1/2/a.png')).toBe(true)
    expect(previewableImage('https://media.discordapp.net/a.png')).toBe(true)
    expect(previewableImage('https://exemple.fr/a.png')).toBe(false)
  })
})
