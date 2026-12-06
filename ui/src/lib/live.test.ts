import { describe, expect, it } from 'vitest'

import { LIVE_TOPICS, isLiveMessage, queryKeysFor, reconnectDelay, TOPIC_DOMAINS } from '@/lib/live'

const lowest = () => 0

describe('mise à jour en direct', () => {
  it('reconnaît les sujets du serveur', () => {
    expect(isLiveMessage('equipes')).toBe(true)
    expect(isLiveMessage('*')).toBe(true)
    expect(isLiveMessage('inconnu')).toBe(false)
    expect(Object.keys(TOPIC_DOMAINS).toSorted()).toStrictEqual([...LIVE_TOPICS].toSorted())
  })

  it('un sujet recharge ses domaines, sous le serveur', () => {
    const keys = queryKeysFor('42', 'steam')
    expect(keys).toContainEqual(['guild', '42', 'accueil'])
    expect(keys).toContainEqual(['guild', '42', 'activite'])
    expect(keys.every((key) => key[0] === 'guild' && key[1] === '42')).toBe(true)
    expect(queryKeysFor('42', 'equipes')).toContainEqual(['guild', '42', 'equipes'])
  })

  it('une alerte raid ou une op close peut entrer dans l’historique d’un clan', () => {
    expect(queryKeysFor('42', 'raid')).toContainEqual(['guild', '42', 'clans'])
    expect(queryKeysFor('42', 'ops')).toContainEqual(['guild', '42', 'clans'])
    expect(queryKeysFor('42', 'clans')).toStrictEqual([['guild', '42', 'clans']])
  })

  it('une cible peut ajouter ou retirer un district : la liste des districts suit', () => {
    expect(queryKeysFor('42', 'cibles')).toContainEqual(['guild', '42', 'raid', 'districts'])
    expect(queryKeysFor('42', 'raid')).toContainEqual(['guild', '42', 'raid'])
  })

  it('la configuration recharge aussi les droits ; `*` recharge tout', () => {
    expect(queryKeysFor('42', 'config')).toContainEqual(['me'])
    expect(queryKeysFor('42', 'journal')).not.toContainEqual(['me'])
    expect(queryKeysFor('42', '*')).toStrictEqual([['guild', '42'], ['me']])
  })

  it('les classements suivent les cycles, les ops, les alertes et Steam', () => {
    // Steam : temps total relevé (classement « Temps total Steam ») et sessions de jeu (temps de jeu).
    for (const topic of ['cycles', 'ops', 'raid', 'steam'] as const) {
      expect(queryKeysFor('42', topic)).toContainEqual(['guild', '42', 'stats'])
    }
    // La fiche d'un membre montre aussi le relevé Steam.
    expect(queryKeysFor('42', 'steam')).toContainEqual(['guild', '42', 'membres'])
  })

  it('reconnexion : attente croissante, plafonnée', () => {
    expect(reconnectDelay(0, lowest)).toBe(500)
    expect(reconnectDelay(3, lowest)).toBe(4000)
    expect(reconnectDelay(20, () => 1)).toBe(30_000)
  })
})
