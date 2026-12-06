// Maquette de l'alerte raid : bases du cycle (district nommé et colonie), une alerte en cours, historique. État en mémoire ; règles du bot
// reprises à l'essentiel (une alerte à la fois par base, clôture par le lanceur, un défenseur ou le staff).

import type {
  GuildAccess,
  MemberRef,
  Perm,
  RaidAlertClose,
  RaidAlertView,
  RaidBaseInput,
  RaidBaseView,
  RaidBoard,
} from '@/api/types'
import { COLONY_ERROR, readColony } from '@/lib/raid'

import { DISTRICTS, placeLabel, resolveDistrict } from './districts'
import type { DistrictHolder } from './districts'
import { ME, member, nextId, NOW } from './fixtures'

type Route = (
  method: string,
  pattern: string,
  handler: (m: string[], p: URLSearchParams, body: unknown) => unknown,
) => void

export type RaidDeps = {
  route: Route
  requireGuild: (guildId: string, perm?: Perm | 'admin') => GuildAccess
  fail: (status: number, message: string) => Error
}

const MINUTE = 60_000
const iso = (at: number) => new Date(at).toISOString()

const TEAMS = [
  { id: 'team-alpha', name: 'Alpha' },
  { id: 'team-bravo', name: 'Bravo' },
  { id: 'team-charlie', name: 'Charlie' },
]
/** Équipe du compte connecté. */
const MY_TEAM = 'team-alpha'

const base = (teamIndex: number, district: RaidBaseView['district'], colony: number, by: MemberRef): RaidBaseView => {
  const team = TEAMS[teamIndex] ?? TEAMS[0]
  return {
    id: `base-${team?.id}`,
    teamId: team?.id ?? '',
    teamName: team?.name ?? '',
    district,
    colony,
    label: placeLabel(district, colony),
    updatedBy: by,
    updatedAt: iso(NOW - 26 * 60 * MINUTE),
  }
}

/** Alpha dans Fall Rock ; Bravo déclarée avant les districts nommés (« District 3 · colonie 40 »). */
const BASES: RaidBaseView[] = [base(0, DISTRICTS[0] ?? null, 12, ME), base(1, null, 40, member(3))]

/** Bases, pour le décompte et la fusion des districts. */
export const raidBaseHolders = (): DistrictHolder[] => BASES

/** Libellé à jour (un district corrigé change le libellé de ses bases). */
const fresh = (b: RaidBaseView): RaidBaseView => ({
  ...b,
  label: b.district ? placeLabel(b.district, b.colony) : b.label,
})

type AlertState = Omit<RaidAlertView, 'mine' | 'canClose'>

const alertOf = (b: RaidBaseView, raisedBy: MemberRef, raisedAt: number): AlertState => ({
  id: nextId(),
  baseId: b.id,
  teamName: b.teamName,
  baseLabel: b.label,
  raisedBy,
  raisedAt: iso(raisedAt),
  warnedCount: 2,
  escalatedAt: null,
  voiceChannelId: null,
  messageUrl: null,
  responders: [],
  closedAt: null,
  closedBy: null,
  outcome: null,
  attacker: null,
})

const ALERTS: AlertState[] = [
  { ...alertOf(BASES[1] ?? base(1, null, 40, ME), member(4), NOW - 3 * MINUTE), responders: [member(3)] },
  {
    ...alertOf(BASES[0] ?? base(0, null, 12, ME), member(2), NOW - 2 * 24 * 60 * MINUTE),
    closedAt: iso(NOW - 2 * 24 * 60 * MINUTE + 25 * MINUTE),
    closedBy: member(2),
    outcome: 'repousse',
    attacker: '[KRA]',
    responders: [ME, member(1)],
  },
  {
    ...alertOf(BASES[1] ?? base(1, null, 40, ME), member(5), NOW - 5 * 24 * 60 * MINUTE),
    closedAt: iso(NOW - 5 * 24 * 60 * MINUTE + 120 * MINUTE),
  },
]

let defense: boolean | null = false

const manager = (guild: GuildAccess) => guild.perms.includes('raid.gerer')
const byRecent = (a: AlertState, b: AlertState) => b.raisedAt.localeCompare(a.raisedAt)

const view = (alert: AlertState, guild: GuildAccess): RaidAlertView => {
  const mine = alert.responders.some((r) => r.id === ME.id)
  const open = alert.closedAt === null
  return { ...alert, mine, canClose: open && (mine || alert.raisedBy.id === ME.id || manager(guild)) }
}

export const registerRaidRoutes = ({ route, requireGuild, fail }: RaidDeps) => {
  const G = '/api/guilds/:g'
  const findAlert = (id: string) => {
    const alert = ALERTS.find((item) => item.id === decodeURIComponent(id))
    if (!alert) throw fail(404, "Cette alerte n'existe pas (ou plus) sur ce serveur.")
    return alert
  }
  route('GET', `${G}/raid`, (m): RaidBoard => {
    const guild = requireGuild(m[1] ?? '', 'raid.alerter')
    return {
      bases: BASES.map((b) => fresh(b)),
      open: ALERTS.filter((a) => a.closedAt === null)
        .toSorted(byRecent)
        .map((a) => view(a, guild)),
      history: ALERTS.filter((a) => a.closedAt !== null)
        .toSorted(byRecent)
        .map((a) => view(a, guild)),
      myBaseIds: BASES.filter((b) => b.teamId === MY_TEAM).map((b) => b.id),
      teams: manager(guild) ? TEAMS : TEAMS.filter((t) => t.id === MY_TEAM),
      canManage: manager(guild),
      defense,
      limits: { baseCooldownMinutes: 5, hourlyLimit: 3 },
    }
  })
  route('PUT', `${G}/raid/bases/:team`, (m, _p, body): RaidBaseView => {
    const guild = requireGuild(m[1] ?? '', 'raid.alerter')
    const team = TEAMS.find((t) => t.id === decodeURIComponent(m[2] ?? ''))
    if (!team) throw fail(422, "Cette équipe n'existe pas (ou plus) sur ce serveur.")
    if (team.id !== MY_TEAM && !manager(guild)) {
      throw fail(403, 'Seuls les titulaires d’une équipe déclarent sa base ; un Lieutenant peut la corriger.')
    }
    const input = body as RaidBaseInput
    const colony = readColony(String(input.colony))
    if (colony === null) throw fail(422, COLONY_ERROR)
    const district = resolveDistrict(input.district, input.tier)
    if (!district.ok) throw fail(422, district.error)
    const saved: RaidBaseView = {
      id: `base-${team.id}`,
      teamId: team.id,
      teamName: team.name,
      district: district.value,
      colony,
      label: placeLabel(district.value, colony),
      updatedBy: ME,
      updatedAt: iso(Date.now()),
    }
    const index = BASES.findIndex((b) => b.teamId === team.id)
    if (index === -1) BASES.push(saved)
    else BASES[index] = saved
    return saved
  })
  route('POST', `${G}/raid/alertes`, (m, _p, body): RaidAlertView => {
    const guild = requireGuild(m[1] ?? '', 'raid.alerter')
    const target = BASES.find((b) => b.id === (body as { baseId: string }).baseId)
    if (!target) throw fail(404, "Cette base n'est pas déclarée sur un cycle en cours.")
    if (ALERTS.some((a) => a.baseId === target.id && a.closedAt === null)) {
      throw fail(409, 'Une alerte est déjà en cours sur cette base : rejoins-la avec « J’arrive ».')
    }
    const alert = alertOf(target, ME, Date.now())
    ALERTS.push(alert)
    return view(alert, guild)
  })
  route('PUT', `${G}/raid/alertes/:alert/arrive`, (m): RaidAlertView => {
    const guild = requireGuild(m[1] ?? '', 'raid.alerter')
    const alert = findAlert(m[2] ?? '')
    if (alert.closedAt !== null) throw fail(409, 'Cette alerte est close.')
    if (!alert.responders.some((r) => r.id === ME.id)) alert.responders = [...alert.responders, ME]
    return view(alert, guild)
  })
  route('POST', `${G}/raid/alertes/:alert/cloture`, (m, _p, body): RaidAlertView => {
    const guild = requireGuild(m[1] ?? '', 'raid.alerter')
    const alert = findAlert(m[2] ?? '')
    if (alert.closedAt !== null) throw fail(409, 'Cette alerte est déjà close.')
    if (!view(alert, guild).canClose) {
      throw fail(
        403,
        'Seuls la personne qui a lancé l’alerte, un défenseur (« J’arrive ») ou un Lieutenant peuvent la clore.',
      )
    }
    const input = body as RaidAlertClose
    Object.assign(alert, {
      closedAt: iso(Date.now()),
      closedBy: ME,
      outcome: input.outcome,
      attacker: input.attacker?.trim() || null,
    })
    return view(alert, guild)
  })
  route('PUT', `${G}/raid/defense`, (m, _p, body) => {
    requireGuild(m[1] ?? '', 'raid.alerter')
    if (defense === null) throw fail(409, 'Aucun rôle Défense n’est réglé.')
    defense = (body as { active: boolean }).active
    return { active: defense }
  })
}
