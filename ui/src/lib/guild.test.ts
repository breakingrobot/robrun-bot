import { describe, expect, it } from 'vitest'

import type { GuildAccess } from '@/api/types'
import { GUILD_PAGES, visiblePages } from '@/lib/guild'
import { tabPages } from '@/organisms/GuildTabBar'
import { TEST_GUILD } from '@/test/render'

/** Compte qui voit tout : chaque page du menu doit apparaître. */
const everything: GuildAccess = {
  ...TEST_GUILD,
  perms: [
    'steam.voir',
    'op.repondre',
    'raid.alerter',
    'cible.voir',
    'clan.voir',
    'minuteur.utiliser',
    'mates.chercher',
    'notifications.regler',
    'sanction.voir',
    'encyclopedie.consulter',
    'bonplan.proposer',
    'annonces.voir',
    'stats.voir',
    'site.journal',
    'site.page_publique',
    'infos.regler',
  ],
}

const keys = (section: 'serveur' | 'reglages') =>
  visiblePages(everything)
    .filter((page) => page.section === section)
    .map((page) => page.key)

describe('menu du serveur', () => {
  it('suit l’ordre des modules de la documentation, pages du quotidien et du staff à leur place', () => {
    expect(keys('serveur')).toStrictEqual([
      'accueil',
      'cycles',
      'equipes',
      'ops',
      'raid',
      'cibles',
      'clans',
      'minuteurs',
      'mates',
      'notifications',
      'sanctions',
      'encyclopedie',
      'bonsplans',
      'annonces',
      'classements',
      'guerre',
      'membres',
      'activite',
      'fiche',
      'journal',
    ])
    expect(keys('reglages')).toStrictEqual(['permissions', 'configuration', 'sante', 'page-publique', 'infos'])
  })

  it('n’oublie aucune page', () => {
    expect(visiblePages(everything)).toHaveLength(GUILD_PAGES.length)
  })

  it('garde les raccourcis du quotidien dans la barre du bas', () => {
    expect(tabPages(everything).map((page) => page.key)).toStrictEqual(['accueil', 'equipes', 'cycles', 'membres'])
  })

  it('ouvre la page Configuration à qui règle l’accueil, sans les autres réglages', () => {
    const welcomeOnly: GuildAccess = { ...TEST_GUILD, isAdmin: false, perms: ['accueil.regler'] }
    const pages = visiblePages(welcomeOnly).filter((page) => page.section === 'reglages')
    expect(pages.map((page) => page.key)).toStrictEqual(['configuration'])
  })
})
