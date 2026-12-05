// Maquette des minuteurs : quelques minuteurs du clan, améliorations et durées de référence. État en mémoire ;
// règles du bot reprises à l'essentiel (durées calculées, noms uniques, dix minuteurs au plus).

import type {
  GuildAccess,
  MemberRef,
  Perm,
  TimerBoard,
  TimerCreate,
  TimerKind,
  TimerSettingView,
  TimerUpgrades,
  TimerView,
} from '@/api/types'
import { checkTimerDraft } from '@/lib/minuteurs'

import { ME, member, nextId, NOW } from './fixtures'

type Route = (
  method: string,
  pattern: string,
  handler: (m: string[], p: URLSearchParams, body: unknown) => unknown,
) => void

export type MinuteursDeps = {
  route: Route
  requireGuild: (guildId: string, perm?: Perm | 'admin') => GuildAccess
  fail: (status: number, message: string) => Error
}

const MINUTE = 60_000
const MAX_ACTIVE = 10
const iso = (at: number) => new Date(at).toISOString()

const LABELS: Record<TimerKind, string> = {
  culture: 'Culture',
  labo: 'Labo',
  congelateur: 'Congélateur',
  cargo: 'Ouverture de cargo',
  coffre: 'Ouverture de coffre',
  blanchiment: 'Blanchiment',
}

const setting = (key: string, label: string, value: number, percent = false): TimerSettingView => ({
  key,
  label,
  unit: percent ? 'percent' : 'minutes',
  value,
  defaultValue: value,
  min: percent ? 0 : 1,
  max: percent ? (key === 'cargo.outil' ? 30 : 200) : 1440,
})

const SETTINGS: TimerSettingView[] = [
  setting('culture', 'Culture, sans amélioration', 60),
  setting('culture.ventilateur', 'Culture : gain de vitesse du ventilateur', 12, true),
  setting('culture.pompe', 'Culture : gain de vitesse de la pompe à eau', 14, true),
  setting('culture.lampe_uv', 'Culture : gain de vitesse de la lampe UV', 24, true),
  setting('labo.reacteur1', 'Labo, réacteur I (cycles cumulés)', 60),
  setting('labo.reacteur2', 'Labo, réacteur II (cycles cumulés)', 54),
  setting('labo.reacteur3', 'Labo, réacteur III (cycles cumulés)', 48),
  setting('congelateur', 'Congélateur', 6),
  setting('cargo', 'Ouverture de cargo, sans outil', 30),
  setting('coffre', 'Ouverture de coffre, sans outil', 60),
  setting('cargo.outil', 'Ouverture : temps gagné par outil', 20, true),
  setting('blanchiment', 'Blanchiment d’un lot', 60),
]

let upgrades: TimerUpgrades = { fan: true, pump: false, uvLamp: true, reactor: 2, tools: 1 }

const value = (key: string) => SETTINGS.find((s) => s.key === key)?.value ?? 0

/** Durée en secondes, mêmes règles que le bot. */
const seconds = (kind: TimerKind): number => {
  switch (kind) {
    case 'culture': {
      const gain =
        (upgrades.fan ? value('culture.ventilateur') : 0) +
        (upgrades.pump ? value('culture.pompe') : 0) +
        (upgrades.uvLamp ? value('culture.lampe_uv') : 0)
      return Math.round((value('culture') * 60 * 100) / (100 + gain))
    }
    case 'labo': {
      return value(`labo.reacteur${upgrades.reactor}`) * 60
    }
    case 'cargo':
    case 'coffre': {
      const gain = Math.min(90, upgrades.tools * value('cargo.outil'))
      return Math.max(60, Math.floor((value(kind) * 60 * (100 - gain)) / 100))
    }
    default: {
      return value(kind) * 60
    }
  }
}

type TimerState = Omit<TimerView, 'mine'>

type Started = { kind: TimerKind; name: string; owner: MemberRef; startedAt: number; span: number }

const timerOf = ({ kind, name, owner, startedAt, span }: Started): TimerState => ({
  id: nextId(),
  kind,
  name,
  owner,
  seconds: span,
  custom: false,
  startedAt: iso(startedAt),
  dueAt: iso(startedAt + span * 1000),
  finishedAt: null,
})

const TIMERS: TimerState[] = [
  timerOf({ kind: 'culture', name: 'Plants du nord', owner: ME, startedAt: NOW - 12 * MINUTE, span: 2400 }),
  timerOf({ kind: 'labo', name: 'Labo', owner: ME, startedAt: NOW - 70 * MINUTE, span: 3240 }),
  timerOf({ kind: 'cargo', name: 'Ouverture de cargo', owner: member(2), startedAt: NOW - 5 * MINUTE, span: 1440 }),
  timerOf({ kind: 'blanchiment', name: 'Blanchiment', owner: member(4), startedAt: NOW - 20 * MINUTE, span: 3600 }),
]
// Le labo est terminé : message privé envoyé.
const [, done] = TIMERS
if (done) done.finishedAt = done.dueAt

const view = (timer: TimerState): TimerView => ({ ...timer, mine: timer.owner.id === ME.id })
const running = (timer: TimerState) => timer.finishedAt === null

export const registerMinuteursRoutes = ({ route, requireGuild, fail }: MinuteursDeps) => {
  const G = '/api/guilds/:g'
  const mine = (id: string) => {
    const timer = TIMERS.find((t) => t.id === decodeURIComponent(id) && t.owner.id === ME.id)
    if (!timer) throw fail(404, 'Ce minuteur n’existe pas (ou plus), ou il n’est pas à toi.')
    return timer
  }
  const tooMany = () =>
    fail(409, `Tu as déjà ${MAX_ACTIVE} minuteurs en cours : arrête-en un avec \`/minuteur arreter\`.`)
  route('GET', `${G}/minuteurs`, (m): TimerBoard => {
    const guild = requireGuild(m[1] ?? '', 'minuteur.utiliser')
    const own = TIMERS.filter((t) => t.owner.id === ME.id)
    return {
      mine: [...own.filter((t) => running(t)), ...own.filter((t) => !running(t))].map((t) => view(t)),
      clan: TIMERS.filter((t) => running(t))
        .toSorted((a, b) => a.dueAt.localeCompare(b.dueAt))
        .map((t) => view(t)),
      kinds: (Object.keys(LABELS) as TimerKind[]).map((kind) => ({
        kind,
        label: LABELS[kind],
        seconds: seconds(kind),
      })),
      upgrades,
      settings: SETTINGS,
      canManage: guild.perms.includes('minuteur.regler'),
      maxActive: MAX_ACTIVE,
    }
  })
  route('POST', `${G}/minuteurs`, (m, _p, body): TimerView => {
    requireGuild(m[1] ?? '', 'minuteur.utiliser')
    const input = body as TimerCreate
    const checked = checkTimerDraft(input.kind, { name: input.name ?? '', minutes: String(input.minutes ?? '') })
    if (!checked.ok) throw fail(422, checked.error)
    const taken = TIMERS.filter((t) => t.owner.id === ME.id && running(t)).map((t) => t.name.toLowerCase())
    if (taken.length >= MAX_ACTIVE) throw tooMany()
    const wanted = checked.value.name ?? LABELS[input.kind]
    let name = wanted
    for (let n = 2; taken.includes(name.toLowerCase()); n += 1) name = `${wanted} ${n}`
    const span = checked.value.minutes === undefined ? seconds(input.kind) : checked.value.minutes * 60
    const timer = {
      ...timerOf({ kind: input.kind, name, owner: ME, startedAt: Date.now(), span }),
      custom: checked.value.minutes !== undefined,
    }
    TIMERS.push(timer)
    return view(timer)
  })
  route('DELETE', `${G}/minuteurs/:timer`, (m) => {
    requireGuild(m[1] ?? '', 'minuteur.utiliser')
    TIMERS.splice(TIMERS.indexOf(mine(m[2] ?? '')), 1)
    return null
  })
  route('POST', `${G}/minuteurs/:timer/relance`, (m): TimerView => {
    requireGuild(m[1] ?? '', 'minuteur.utiliser')
    const timer = mine(m[2] ?? '')
    if (!running(timer) && TIMERS.filter((t) => t.owner.id === ME.id && running(t)).length >= MAX_ACTIVE) {
      throw tooMany()
    }
    const span = timer.custom ? timer.seconds : seconds(timer.kind)
    Object.assign(timer, {
      seconds: span,
      startedAt: iso(Date.now()),
      dueAt: iso(Date.now() + span * 1000),
      finishedAt: null,
    })
    return view(timer)
  })
  route('PUT', `${G}/minuteurs/ameliorations`, (m, _p, body): TimerUpgrades => {
    requireGuild(m[1] ?? '', 'minuteur.utiliser')
    const input = body as TimerUpgrades
    if (input.reactor < 1 || input.reactor > 3) throw fail(422, 'Le réacteur du labo va de 1 à 3.')
    if (input.tools < 0 || input.tools > 3) throw fail(422, 'Les outils d’ouverture vont de 0 à 3.')
    upgrades = input
    return upgrades
  })
  route('PUT', `${G}/minuteurs/reglages/:key`, (m, _p, body): TimerSettingView => {
    requireGuild(m[1] ?? '', 'minuteur.regler')
    const target = SETTINGS.find((s) => s.key === decodeURIComponent(m[2] ?? ''))
    if (!target) throw fail(404, 'Ce réglage n’existe pas.')
    const next = (body as { value: number }).value
    if (next < target.min || next > target.max) {
      throw fail(422, `« ${target.label} » va de ${target.min} à ${target.max}.`)
    }
    target.value = next
    return target
  })
}
