import { describe, expect, it } from 'vitest'

import type { GuildAccess } from '@/api/types'
import { allCommands, filterCommands } from '@/lib/palette'
import type { PaletteSources } from '@/lib/palette'
import { TEST_GUILD, TEST_ME } from '@/test/render'

const sources = (guild: GuildAccess): PaletteSources => ({
  me: { ...TEST_ME, guilds: [guild, { ...guild, id: '2', name: 'Autre serveur' }] },
  guild,
  members: [{ id: '42', name: 'Élodie', avatarUrl: null }],
})

const labels = (guild: GuildAccess, query: string) =>
  filterCommands(allCommands(sources(guild)), query).map((section) => [
    section.group,
    section.commands.map((command) => command.label),
  ])

describe('palette de commandes', () => {
  it('sans recherche : pages, actions et serveurs seulement', () => {
    const groups = labels(TEST_GUILD, '').map(([group]) => group)
    expect(groups).toStrictEqual(['pages', 'actions', 'serveurs'])
  })

  it('cherche sans accents, dans les sources ouvertes au compte', () => {
    const guild: GuildAccess = {
      ...TEST_GUILD,
      perms: ['steam.voir', 'membre.fiche'],
    }
    expect(labels(guild, 'elodie')).toStrictEqual([['membres', ['Élodie']]])
    expect(labels(guild, 'equipes')).toStrictEqual([['pages', ['Équipes']]])
    expect(labels(guild, 'steam')).toStrictEqual([['actions', ['Lier mon compte Steam']]])
  })

  it('n’ouvre que ce que les droits permettent', () => {
    const member: GuildAccess = { ...TEST_GUILD, isAdmin: false, inGroup: false, perms: ['steam.voir'] }
    expect(labels(member, 'elodie')).toStrictEqual([])
    // Hors du clan : rien à lier.
    expect(labels(member, 'steam')).toStrictEqual([])
    expect(labels(member, 'membres')).toStrictEqual([['pages', ['Membres']]])
    expect(labels(member, 'permissions')).toStrictEqual([])
    expect(labels(member, 'theme')).toStrictEqual([['actions', ['Basculer le thème']]])
  })
})
