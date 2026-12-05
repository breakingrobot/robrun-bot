// Maquette des annonces Steam : trois patch notes (une publiée avec résumé, une publiée, une antérieure au salon),
// et une annonce du staff. État en mémoire ; mêmes règles que le bot pour le résumé (Lead du clan, 1000 caractères,
// vide = retrait) et pour l'annonce du staff (Lead du clan, saisie validée, salon où le bot écrit).

import type {
  AnnonceSummaryInput,
  AnnonceView,
  AnnoncesBoard,
  ChannelRef,
  GuildAccess,
  Perm,
  StaffAnnonceInput,
  StaffAnnonceView,
} from '@/api/types'
import { checkSummary } from '@/lib/annonces'
import { checkStaffDraft, parseColor } from '@/lib/annonces-staff'

import { ME, member, NOW, ROLES } from './fixtures'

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

const CHANNELS: ChannelRef[] = [
  { id: '5001', name: 'annonces' },
  { id: '5002', name: 'staff' },
]

const STAFF: StaffAnnonceView[] = [
  {
    id: 'staff-1',
    title: 'Op de ce soir',
    bodyHtml: '<p>Rendez-vous à <strong>21 h</strong> sur le vocal Op. Pensez aux munitions.</p>',
    color: 0xe6_7e_22,
    imageUrl: null,
    mention: '@Soldat',
    channelId: '5001',
    channelName: 'annonces',
    messageUrl: 'https://discord.com/channels/1/5001/7',
    author: member(4),
    postedAt: iso(NOW - 3 * 60 * 60_000),
  },
]

const escape = (text: string) => text.replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;')

const mentionLabel = (input: StaffAnnonceInput): string | null => {
  if (input.mention === 'here') return '@here'
  if (input.mention === 'everyone') return '@everyone'
  if (input.mention === 'role') return `@${ROLES.find((item) => item.id === input.roleId)?.name ?? 'rôle'}`
  return null
}

const manager = (guild: GuildAccess) => guild.inGroup && guild.perms.includes('annonces.gerer')
const publisher = (guild: GuildAccess) => guild.inGroup && guild.perms.includes('annonces.publier')

export const registerAnnoncesRoutes = ({ route, requireGuild, fail }: AnnoncesDeps) => {
  const G = '/api/guilds/:g'
  route('GET', `${G}/annonces`, (m): AnnoncesBoard => {
    const guild = requireGuild(m[1] ?? '', 'annonces.voir')
    const canPublish = publisher(guild)
    return {
      items: ANNONCES,
      canManage: manager(guild),
      channelConfigured: true,
      canPublish,
      publishChannels: canPublish ? CHANNELS : [],
      mentionRoles: canPublish ? ROLES : [],
      staffItems: STAFF,
    }
  })
  route('POST', `${G}/annonces/publier`, (m, _p, body): StaffAnnonceView => {
    const guild = requireGuild(m[1] ?? '', 'annonces.publier')
    if (!publisher(guild)) throw fail(422, 'Tu dois être membre du clan pour publier une annonce.')
    const checked = checkStaffDraft(body as StaffAnnonceInput)
    if (!checked.ok) throw fail(422, Object.values(checked.errors)[0] ?? 'Saisie invalide.')
    const input = checked.value
    const channel = CHANNELS.find((item) => item.id === input.channelId)
    if (!channel) throw fail(422, 'Salon introuvable sur ce serveur.')
    const color = parseColor(input.color)
    const published: StaffAnnonceView = {
      id: `staff-${STAFF.length + 1}`,
      title: input.title,
      bodyHtml: `<p>${escape(input.text)}</p>`,
      color: color.ok ? color.value : 0x58_65_f2,
      imageUrl: input.imageUrl || null,
      mention: mentionLabel(input),
      channelId: channel.id,
      channelName: channel.name,
      messageUrl: `https://discord.com/channels/1/${channel.id}/${STAFF.length + 100}`,
      author: ME,
      postedAt: new Date().toISOString(),
    }
    STAFF.unshift(published)
    return published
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
