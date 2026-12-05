import { describe, expect, it } from 'vitest'

import type { NotificationKindView } from '@/api/types'
import { deliveryLabel, kindSource, parseClock, quietError } from '@/lib/notifications'

const kind = (over: Partial<NotificationKindView> = {}): NotificationKindView => ({
  kind: 'raid',
  label: 'Alerte raid (défenseurs en jeu)',
  description: '',
  imposed: false,
  choice: null,
  staffDefault: null,
  factoryDefault: 'dm',
  effective: 'dm',
  ...over,
})

describe('kindSource', () => {
  it('dit d’où vient le réglage qui s’applique', () => {
    expect(kindSource(kind({ imposed: true }))).toBe('Imposé : toujours en message privé')
    expect(kindSource(kind({ choice: 'off', effective: 'off' }))).toBe('Votre choix')
    expect(kindSource(kind({ staffDefault: 'mention', effective: 'mention' }))).toBe('Défaut du serveur')
    expect(kindSource(kind())).toBe('Défaut d’usine')
    expect(deliveryLabel('mention')).toBe('Mention')
  })
})

describe('heures de silence', () => {
  it('lit les heures comme le bot', () => {
    expect(parseClock('7h30')).toBe(450)
    expect(parseClock(' 23:05 ')).toBe(1385)
    for (const wrong of ['24:00', '23:60', '23', '', '123:00', '7:3']) expect(parseClock(wrong)).toBeNull()
  })

  it('explique ce qui ne va pas avant l’envoi', () => {
    expect(quietError('23:00', '07:30')).toBeNull()
    expect(quietError('23:00', '25:00')).toMatch(/HH:MM/u)
    expect(quietError('08:00', '8h00')).toMatch(/différer/u)
  })
})
