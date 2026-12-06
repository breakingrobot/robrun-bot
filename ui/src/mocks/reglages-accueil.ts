// Maquette des réglages de l'accueil : réglages en mémoire, salons fictifs du serveur.

import type { GuildAccess, Perm, WelcomeSettings, WelcomeUpdate } from '@/api/types'
import { checkWelcome } from '@/lib/reglages-accueil'

import { NOW } from './fixtures'

type Route = (
  method: string,
  pattern: string,
  handler: (m: string[], p: URLSearchParams, body: unknown) => unknown,
) => void

export type WelcomeDeps = {
  route: Route
  requireGuild: (guildId: string, perm?: Perm | 'admin') => GuildAccess
  fail: (status: number, message: string) => Error
}

const PATH = '/api/guilds/:g/config/accueil'
/** Premier paramètre de l'adresse (serveur). */
const at = (match: string[]) => decodeURIComponent(match[1] ?? '')

const CHANNELS = [
  { id: '9001', name: 'bienvenue' },
  { id: '9002', name: 'reglement' },
  { id: '9003', name: 'candidatures' },
  { id: '9004', name: 'general' },
  { id: '9005', name: 'departs' },
]

const settings = new Map<string, WelcomeSettings>()

const base = (guild: GuildAccess): WelcomeSettings => ({
  channelId: '9001',
  text: '',
  imageUrl: '',
  rulesChannelId: '9002',
  applyChannelId: '9003',
  generalChannelId: '',
  leaveChannelId: '',
  leaveEnabled: true,
  defaultText:
    'Ravi de te voir parmi nous ! Installe-toi, jette un œil aux salons du serveur et n’hésite pas à dire bonjour.',
  guildName: guild.name,
  memberCount: 87,
  channels: CHANNELS,
  updatedAt: null,
  postProblems: [],
})

const current = (guild: GuildAccess) => settings.get(guild.id) ?? base(guild)

export const registerWelcomeRoutes = ({ route, requireGuild, fail }: WelcomeDeps) => {
  route('GET', PATH, (m) => current(requireGuild(at(m), 'accueil.regler')))
  route('PUT', PATH, (m, _p, body) => {
    const guild = requireGuild(at(m), 'accueil.regler')
    const checked = checkWelcome(body as WelcomeUpdate)
    if (!checked.ok) throw fail(422, checked.error)
    const known = new Set(CHANNELS.map((channel) => channel.id))
    const chosen: [string, string][] = [
      ['Salon de bienvenue', checked.value.channelId],
      ['Salon du règlement', checked.value.rulesChannelId],
      ['Salon des candidatures', checked.value.applyChannelId],
      ['Salon de discussion', checked.value.generalChannelId],
      ['Salon des départs', checked.value.leaveChannelId],
    ]
    const missing = chosen.find(([, id]) => id && !known.has(id))
    if (missing) {
      throw fail(422, `${missing[0]} introuvable sur ce serveur (supprimé ?) : choisis un salon textuel dans la liste.`)
    }
    const saved = { ...current(guild), ...checked.value, updatedAt: new Date(NOW).toISOString() }
    settings.set(guild.id, saved)
    return saved
  })
}
