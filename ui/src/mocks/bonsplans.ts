// Maquette des bons plans : quelques bons plans validés, une proposition en attente, une refusée. État en mémoire ;
// règles du bot reprises à l'essentiel (relecture par un autre que l'auteur, vote sur un validé, retrait).

import type { BonPlanBoard, BonPlanCreate, BonPlanDecision, BonPlanView, GuildAccess, Perm } from '@/api/types'
import { checkDraft } from '@/lib/bonsplans'

import { daysAgo, ME, member, nextId } from './fixtures'

type Route = (
  method: string,
  pattern: string,
  handler: (m: string[], p: URLSearchParams, body: unknown) => unknown,
) => void

export type BonsPlansDeps = {
  route: Route
  requireGuild: (guildId: string, perm?: Perm | 'admin') => GuildAccess
  fail: (status: number, message: string) => Error
}

const CATEGORIES: BonPlanBoard['categories'] = [
  { code: 'argent', label: 'Argent et revente', emoji: '💰' },
  { code: 'braquage', label: 'Braquages', emoji: '🏦' },
  { code: 'base', label: 'Base et construction', emoji: '🏠' },
  { code: 'combat', label: 'Combat et raids', emoji: '⚔️' },
  { code: 'astuce', label: 'Astuces diverses', emoji: '💡' },
]

type PlanState = Omit<BonPlanView, 'voted' | 'mine' | 'canVote' | 'canReview' | 'canWithdraw'> & {
  voters: string[]
}

type Seed = {
  title: string
  body: string
  category: BonPlanView['category']
  status: BonPlanView['status']
  author: number
  voters?: number[]
}

const plan = ({ title, body, category, status, author, voters = [] }: Seed): PlanState => ({
  id: nextId(),
  title,
  body,
  category,
  link: null,
  status,
  author: member(author),
  createdAt: daysAgo(author + 2),
  reviewedBy: status === 'en_attente' ? null : member(3),
  reviewedAt: status === 'en_attente' ? null : daysAgo(author + 1),
  reviewNote: status === 'refuse' ? 'Déjà dans l’encyclopédie.' : null,
  votes: voters.length,
  voters: voters.map((index) => member(index).id),
})

const PLANS: PlanState[] = [
  plan({
    title: 'Revente au port le soir',
    body: 'Le port rachète 20 % plus cher entre 20 h et minuit.',
    category: 'argent',
    status: 'valide',
    author: 2,
    voters: [0, 4, 5],
  }),
  plan({
    title: 'Braquage de la supérette par le toit',
    body: 'L’échelle derrière le parking évite les caméras.',
    category: 'braquage',
    status: 'valide',
    author: 4,
    voters: [3],
  }),
  plan({
    title: 'Murs en double',
    body: 'Deux couches de murs ralentissent assez pour que la Défense arrive.',
    category: 'base',
    status: 'valide',
    author: 0,
  }),
  plan({
    title: 'Cachette du labo',
    body: 'Le sous-sol de la colonie 12 n’est jamais visité.',
    category: 'astuce',
    status: 'en_attente',
    author: 5,
  }),
  plan({
    title: 'Ma proposition refusée',
    body: 'Une astuce déjà connue de tous.',
    category: 'astuce',
    status: 'refuse',
    author: 0,
  }),
]

const manager = (guild: GuildAccess) => guild.perms.includes('bonplan.valider')

const view = (state: PlanState, guild: GuildAccess): BonPlanView => {
  const { voters, ...rest } = state
  const mine = state.author.id === ME.id
  const inClan = guild.inGroup
  return {
    ...rest,
    votes: voters.length,
    voted: voters.includes(ME.id),
    mine,
    canVote: inClan && state.status === 'valide' && !mine,
    canReview: inClan && manager(guild) && state.status === 'en_attente' && !mine,
    canWithdraw: inClan && ((state.status === 'en_attente' && mine) || (state.status === 'valide' && manager(guild))),
  }
}

const ranked = (a: PlanState, b: PlanState) =>
  b.voters.length - a.voters.length || (b.reviewedAt ?? '').localeCompare(a.reviewedAt ?? '')

export const registerBonsPlansRoutes = ({ route, requireGuild, fail }: BonsPlansDeps) => {
  const G = '/api/guilds/:g/bons-plans'
  const find = (id: string, guild: GuildAccess) => {
    const found = PLANS.find((item) => item.id === decodeURIComponent(id))
    if (!found || (found.status !== 'valide' && found.author.id !== ME.id && !manager(guild))) {
      throw fail(404, "Ce bon plan n'existe pas (ou plus) sur ce serveur.")
    }
    return found
  }
  route('GET', G, (m): BonPlanBoard => {
    const guild = requireGuild(m[1] ?? '', 'bonplan.proposer')
    return {
      plans: PLANS.filter((p) => p.status === 'valide')
        .toSorted(ranked)
        .map((p) => view(p, guild)),
      mine: PLANS.filter((p) => p.author.id === ME.id).map((p) => view(p, guild)),
      pending: manager(guild) ? PLANS.filter((p) => p.status === 'en_attente').map((p) => view(p, guild)) : [],
      categories: CATEGORIES,
      canManage: manager(guild),
      canPropose: guild.inGroup,
    }
  })
  route('POST', G, (m, _p, body): BonPlanView => {
    const guild = requireGuild(m[1] ?? '', 'bonplan.proposer')
    const input = body as BonPlanCreate
    const checked = checkDraft({ ...input, link: input.link ?? '' })
    if (!checked.ok) throw fail(422, checked.error)
    const created: PlanState = {
      ...plan({ ...checked.value, status: 'en_attente', author: 0 }),
      link: checked.value.link,
      createdAt: new Date().toISOString(),
    }
    PLANS.push(created)
    return view(created, guild)
  })
  route('POST', `${G}/:plan/decision`, (m, _p, body): BonPlanView => {
    const guild = requireGuild(m[1] ?? '', 'bonplan.valider')
    const found = find(m[2] ?? '', guild)
    if (found.status !== 'en_attente') throw fail(409, 'Ce bon plan n’est plus en attente.')
    if (found.author.id === ME.id) throw fail(403, 'Tu ne valides pas tes propres bons plans.')
    const input = body as BonPlanDecision
    Object.assign(found, {
      status: input.verdict === 'valider' ? 'valide' : 'refuse',
      reviewedBy: ME,
      reviewedAt: new Date().toISOString(),
      reviewNote: input.verdict === 'refuser' ? input.reason?.trim() || null : null,
    })
    return view(found, guild)
  })
  route('PUT', `${G}/:plan/vote`, (m): BonPlanView => {
    const guild = requireGuild(m[1] ?? '', 'bonplan.proposer')
    const found = find(m[2] ?? '', guild)
    if (!view(found, guild).canVote) throw fail(409, 'On ne vote que pour un bon plan validé, pas le sien.')
    found.voters = found.voters.includes(ME.id) ? found.voters.filter((id) => id !== ME.id) : [...found.voters, ME.id]
    return view(found, guild)
  })
  route('DELETE', `${G}/:plan`, (m) => {
    const guild = requireGuild(m[1] ?? '', 'bonplan.proposer')
    const found = find(m[2] ?? '', guild)
    if (!view(found, guild).canWithdraw) throw fail(403, 'Seuls l’auteur (en attente) ou le staff (validé) retirent.')
    if (found.status === 'en_attente') PLANS.splice(PLANS.indexOf(found), 1)
    else Object.assign(found, { status: 'retire', reviewedBy: ME, reviewedAt: new Date().toISOString() })
  })
}
