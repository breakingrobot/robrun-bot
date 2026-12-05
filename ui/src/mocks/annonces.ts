// Maquette des annonces Steam : trois patch notes (une publiée avec résumé, une publiée, une antérieure au salon).
// État en mémoire ; mêmes règles que le bot pour le résumé (Lead du clan, 1000 caractères, vide = retrait).

import type { AnnonceSummaryInput, AnnonceView, AnnoncesBoard, GuildAccess, Perm } from '@/api/types'
import { checkSummary } from '@/lib/annonces'

import { ME, member, NOW } from './fixtures'

type Route = (
  method: string,
  pattern: string,
  handler: (m: string[], p: URLSearchParams, body: unknown) => unknown,
) => void

export type AnnoncesDeps = {
  route: Route
  requireGuild: (guildId: string, perm?: Perm | 'admin') => GuildAccess
  fail: (status: number, message: string) => Error
}

const DAY = 24 * 60 * 60_000
const iso = (at: number) => new Date(at).toISOString()
const steam = (gid: string) => `https://store.steampowered.com/news/app/4262460/view/${gid}`

const ANNONCES: AnnonceView[] = [
  {
    id: 'annonce-3',
    title: 'Patch 0.3.2 — Raid balance',
    url: steam('5123'),
    author: 'Kefir',
    publishedAt: iso(NOW - 2 * 60 * 60_000),
    status: 'publiee',
    messageUrl: 'https://discord.com/channels/1/2/3',
    bodyHtml:
      '<h2>Fixes</h2><ul><li>Fixed a crash when <strong>raiding</strong> a base</li><li>Turrets no longer shoot allies</li></ul><h3>Balance</h3><p>Raid cooldown lowered to <em>4 minutes</em>.</p>',
    imageUrl: null,
    summary: 'Les tourelles ne tirent plus sur les alliés ; délai entre deux raids ramené à 4 minutes.',
    summaryBy: member(4),
    summaryAt: iso(NOW - 60 * 60_000),
  },
  {
    id: 'annonce-2',
    title: 'Hotfix 0.3.1',
    url: steam('5100'),
    author: 'Kefir',
    publishedAt: iso(NOW - 6 * DAY),
    status: 'publiee',
    messageUrl: 'https://discord.com/channels/1/2/4',
    bodyHtml: '<ul><li>Server stability improvements</li></ul>',
    imageUrl: null,
    summary: null,
    summaryBy: null,
    summaryAt: null,
  },
  {
    id: 'annonce-1',
    title: 'ROB RUN is now in Early Access!',
    url: steam('5001'),
    author: 'Kefir',
    publishedAt: iso(NOW - 31 * DAY),
    status: 'historique',
    messageUrl: null,
    bodyHtml: '<p>Thank you all for playing. See you in the colonies!</p>',
    imageUrl: null,
    summary: null,
    summaryBy: null,
    summaryAt: null,
  },
]

const manager = (guild: GuildAccess) => guild.inGroup && guild.perms.includes('annonces.gerer')

export const registerAnnoncesRoutes = ({ route, requireGuild, fail }: AnnoncesDeps) => {
  const G = '/api/guilds/:g'
  route('GET', `${G}/annonces`, (m): AnnoncesBoard => {
    const guild = requireGuild(m[1] ?? '', 'annonces.voir')
    return { items: ANNONCES, canManage: manager(guild), channelConfigured: true }
  })
  route('PUT', `${G}/annonces/:annonce/resume`, (m, _p, body): AnnonceView => {
    const guild = requireGuild(m[1] ?? '', 'annonces.gerer')
    if (!manager(guild)) throw fail(422, 'Tu dois être membre du clan pour résumer une annonce.')
    const annonce = ANNONCES.find((item) => item.id === decodeURIComponent(m[2] ?? ''))
    if (!annonce) throw fail(404, 'Annonce introuvable.')
    const checked = checkSummary((body as AnnonceSummaryInput).summary)
    if (!checked.ok) throw fail(422, checked.error)
    const summary = checked.value || null
    Object.assign(annonce, {
      summary,
      summaryBy: summary ? ME : null,
      summaryAt: summary ? new Date().toISOString() : null,
    })
    return annonce
  })
}
