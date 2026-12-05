import { describe, expect, it } from 'vitest'

import type { MemberRow } from '@/api/types'
import {
  colorHex,
  colorInt,
  countdown,
  fromLocalInput,
  cycleTitle,
  inactiveSince,
  isInactive,
  PRESENCE_LABELS,
  toLocalInput,
  WIPE_SOURCES,
} from '@/lib/clan'

const row = (overrides: Partial<MemberRow>): MemberRow => ({
  member: { id: '1', name: 'Kestrel', avatarUrl: null },
  linked: true,
  steam: null,
  presence: null,
  playtimeWeek: 0,
  lastSessionAt: null,
  ...overrides,
})

const NOW = Date.parse('2026-12-05T12:00:00Z')

describe('cycles', () => {
  it('compte à rebours du wipe, du plus long au plus court', () => {
    expect(countdown(4 * 86_400 + 3 * 3600 + 59)).toBe('4 j 3 h')
    expect(countdown(5 * 3600 + 7 * 60)).toBe('5 h 07')
    expect(countdown(59)).toBe('moins d’une minute')
    expect(countdown(null)).toBe('wipe passé')
  })

  it('titre : nom du serveur de jeu, sinon son identifiant', () => {
    expect(cycleTitle({ serverId: 'EU-0 1810', serverName: 'Brume Rouge' })).toBe('Brume Rouge · EU-0 1810')
    expect(cycleTitle({ serverId: 'EU-0 1810', serverName: null })).toBe('EU-0 1810')
  })

  it('libellés de la source du wipe et de la présence', () => {
    expect(WIPE_SOURCES.estimation).toContain('ROB RUN Status')
    expect(PRESENCE_LABELS.ingame).toBe('En jeu')
  })
})

describe('couleurs d’équipe', () => {
  it('passe de l’entier 0xRRGGBB au code hexadécimal et retour', () => {
    expect(colorHex(0xe6_7e_22)).toBe('#e67e22')
    expect(colorHex(0x00_00_ff)).toBe('#0000ff')
    expect(colorHex(null)).toBeNull()
    expect(colorInt('#E67E22')).toBe(0xe6_7e_22)
    expect(colorInt('rouge')).toBeNull()
  })
})

describe('filtre d’inactivité', () => {
  it('jours depuis la dernière session ; jamais vu en jeu = inactif', () => {
    const recent = row({ lastSessionAt: '2026-12-03T22:00:00Z' })
    expect(inactiveSince(recent, NOW)).toBe(1)
    expect(isInactive(recent, 7, NOW)).toBe(false)
    expect(isInactive(row({ lastSessionAt: '2026-11-20T22:00:00Z' }), 7, NOW)).toBe(true)
    expect(isInactive(row({ lastSessionAt: null }), 7, NOW)).toBe(true)
  })

  it('compte non lié ou masqué : pas de verdict', () => {
    expect(isInactive(row({ linked: false }), 7, NOW)).toBe(false)
    expect(isInactive(row({ linked: null }), 7, NOW)).toBe(false)
  })

  it('en jeu en ce moment : jamais inactif', () => {
    const playing = row({
      lastSessionAt: '2026-11-01T22:00:00Z',
      presence: { state: 'ingame', gameName: null, since: '' },
    })
    expect(isInactive(playing, 7, NOW)).toBe(false)
  })
})

describe('champs date et heure', () => {
  it('saisie locale ↔ instant ISO, aller-retour sans perte à la minute', () => {
    const iso = fromLocalInput('2026-12-10T20:30')
    expect(iso).not.toBeNull()
    expect(toLocalInput(iso ?? '')).toBe('2026-12-10T20:30')
    expect(fromLocalInput('')).toBeNull()
    expect(fromLocalInput('demain')).toBeNull()
  })
})
