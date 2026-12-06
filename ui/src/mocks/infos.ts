// Maquette des panneaux d'information : textes en mémoire, quelques acceptations du règlement.

import type { GuildAccess, InfoKind, InfoPanel, InfoPanels, InfoPanelUpdate, Perm } from '@/api/types'
import { checkInfoPanel } from '@/lib/infos'

import { ME, MEMBERS, NOW } from './fixtures'

type Route = (
  method: string,
  pattern: string,
  handler: (m: string[], p: URLSearchParams, body: unknown) => unknown,
) => void

export type InfosDeps = {
  route: Route
  requireGuild: (guildId: string, perm?: Perm | 'admin') => GuildAccess
  fail: (status: number, message: string) => Error
}

const G = '/api/guilds/:g'
const at = (match: string[], index = 1) => decodeURIComponent(match[index] ?? '')

const DEFAULTS: Record<InfoKind, Pick<InfoPanel, 'label' | 'defaultTitle' | 'defaultBody' | 'defaultFooter'>> = {
  reglement: {
    label: 'Règlement',
    defaultTitle: '📜 Règlement du serveur',
    defaultBody:
      "1. Respecte tout le monde : ni insulte, ni harcèlement, ni discrimination.\n2. Pas de spam, de publicité ni de contenu choquant.\n3. Pas de triche ni d'exploitation de bug.\n4. Les décisions du staff s'appliquent ; pour en discuter, ouvre un ticket.",
    defaultFooter: 'En restant sur le serveur, tu acceptes ce règlement.',
  },
  aide: {
    label: "Besoin d'aide",
    defaultTitle: "🎫 Besoin d'aide ?",
    defaultBody:
      'Une question, un souci avec un membre, une suggestion ? Envoie un **message privé au bot** : un ticket s’ouvre et le staff te répond en privé, par le bot.',
    defaultFooter: null,
  },
  recrutement: {
    label: 'Recrutement',
    defaultTitle: '📝 Le clan recrute !',
    defaultBody:
      'Pour candidater, envoie un **message privé au bot** avec :\n• ton pseudo et ton profil Steam\n• ton âge\n• ton temps de jeu\n• tes disponibilités',
    defaultFooter: null,
  },
}

const KINDS: InfoKind[] = ['reglement', 'aide', 'recrutement']
const panels = new Map<string, InfoPanel>()

const fresh = (kind: InfoKind): InfoPanel => ({
  kind,
  ...DEFAULTS[kind],
  channelId: kind === 'reglement' ? '1187000000000000101' : null,
  channelName: kind === 'reglement' ? 'règlement' : null,
  title: '',
  body: '',
  imageUrl: '',
  footer: '',
  open: true,
  updatedAt: null,
  updatedBy: null,
  published: kind === 'reglement',
  publishProblem: null,
})

const board = (guild: GuildAccess): InfoPanels => ({
  panels: KINDS.map((kind) => panels.get(`${guild.id}:${kind}`) ?? fresh(kind)),
  acceptRole: { id: '1187000000000000201', name: 'Règlement accepté', color: 0x2e_cc_71 },
  acceptances: {
    total: 3,
    recent: MEMBERS.slice(1, 4).map((member, index) => ({
      member,
      acceptedAt: new Date(NOW - (index + 1) * 3_600_000).toISOString(),
    })),
  },
  ticketsEnabled: true,
})

export const registerInfosRoutes = ({ route, requireGuild, fail }: InfosDeps) => {
  route('GET', `${G}/infos`, (m) => board(requireGuild(at(m), 'infos.regler')))
  route('PUT', `${G}/infos/:kind`, (m, _p, body) => {
    const guild = requireGuild(at(m), 'infos.regler')
    const kind = KINDS.find((candidate) => candidate === at(m, 2))
    if (!kind) throw fail(404, 'Panneau inconnu : reglement, aide ou recrutement.')
    if (!guild.inGroup) throw fail(422, "Tu n'as pas le rôle membre du clan : rien n'est enregistré à ton nom.")
    const checked = checkInfoPanel(kind, body as InfoPanelUpdate)
    if (!checked.ok) throw fail(422, checked.error)
    const current = panels.get(`${guild.id}:${kind}`) ?? fresh(kind)
    panels.set(`${guild.id}:${kind}`, {
      ...current,
      ...checked.value,
      updatedAt: new Date(NOW).toISOString(),
      updatedBy: ME,
    })
    return board(guild)
  })
}
