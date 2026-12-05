// Maquette des notifications personnelles : réglages du compte connecté et défauts du serveur, en mémoire. Règles
// du bot reprises à l'essentiel (rappels d'op imposés, heures de silence vérifiées, défaut du staff sous le choix).

import type {
  GuildAccess,
  NotificationChoiceInput,
  NotificationDelivery,
  NotificationKindView,
  NotificationSettings,
  Perm,
  QuietHoursView,
} from '@/api/types'
import { quietError } from '@/lib/notifications'

type Route = (
  method: string,
  pattern: string,
  handler: (m: string[], p: URLSearchParams, body: unknown) => unknown,
) => void

export type NotificationsDeps = {
  route: Route
  requireGuild: (guildId: string, perm?: Perm | 'admin') => GuildAccess
  fail: (status: number, message: string) => Error
}

type KindDef = Pick<NotificationKindView, 'kind' | 'label' | 'description' | 'imposed' | 'factoryDefault'>

// Mêmes types que le bot (tous branchés).
const KINDS: KindDef[] = [
  {
    kind: 'raid',
    label: 'Alerte raid (défenseurs en jeu)',
    description: "Une base du clan est attaquée pendant une partie, rôle Défense actif. Mention : salon d'alerte.",
    imposed: false,
    factoryDefault: 'dm',
  },
  {
    kind: 'equipe_en_jeu',
    label: 'Mon équipe se connecte',
    description: "Un coéquipier lance le jeu (abonnement « mon équipe se connecte »). Mention : fil de l'équipe.",
    imposed: false,
    factoryDefault: 'dm',
  },
  {
    kind: 'rappel_wipe',
    label: 'Rappels du wipe (24 h et 1 h avant)',
    description: "Rappels avant le wipe, en plus de l'annonce du salon. Mention : salon d'annonce du cycle.",
    imposed: false,
    factoryDefault: 'off',
  },
  {
    kind: 'rappel_op',
    label: "Rappels d'op",
    description: "Rappels d'une op avec la réponse Présent ou Retard : toujours en message privé.",
    imposed: true,
    factoryDefault: 'dm',
  },
  {
    kind: 'minuteur',
    label: 'Minuteur de production terminé',
    description: 'Un minuteur de production arrive à échéance. Pas de salon : la mention devient un message privé.',
    imposed: false,
    factoryDefault: 'dm',
  },
  {
    kind: 'mates',
    label: "Recherche de mates d'une activité suivie",
    description: 'Un groupe se cherche pour une activité suivie. Mention : salon des recherches.',
    imposed: false,
    factoryDefault: 'mention',
  },
]

const choices = new Map<string, NotificationDelivery>([['raid', 'mention']])
const defaults = new Map<string, NotificationDelivery>([['equipe_en_jeu', 'off']])
let quiet: QuietHoursView | null = { start: '00:30', end: '08:00' }

const settings = (guild: GuildAccess): NotificationSettings => ({
  kinds: KINDS.map((def) => {
    const choice = def.imposed ? null : (choices.get(def.kind) ?? null)
    const staffDefault = def.imposed ? null : (defaults.get(def.kind) ?? null)
    return {
      ...def,
      choice,
      staffDefault,
      effective: def.imposed ? 'dm' : (choice ?? staffDefault ?? def.factoryDefault),
    }
  }),
  quiet,
  canAdjust: guild.inGroup,
  canEditDefaults: guild.perms.includes('notifications.defauts'),
})

const set = (store: Map<string, NotificationDelivery>, kind: string, body: unknown) => {
  const { delivery } = body as NotificationChoiceInput
  if (delivery === null) store.delete(kind)
  else store.set(kind, delivery)
}

export const registerNotificationsRoutes = ({ route, requireGuild, fail }: NotificationsDeps) => {
  const G = '/api/guilds/:g/notifications'
  const adjustable = (code: string) => {
    const def = KINDS.find((k) => k.kind === decodeURIComponent(code))
    if (!def) throw fail(404, 'Type de notification inconnu : choisis-le dans la liste de `/notifications regler`.')
    if (def.imposed) {
      throw fail(409, "Les rappels d'op sont imposés à qui a répondu Présent ou Retard : ils ne se règlent pas.")
    }
    return def
  }
  const member = (guildId: string) => {
    const guild = requireGuild(guildId, 'notifications.regler')
    if (!guild.inGroup) throw fail(422, "Tu n'es pas membre du clan : rien n'est enregistré à ton nom.")
    return guild
  }
  route('GET', G, (m) => settings(requireGuild(m[1] ?? '', 'notifications.regler')))
  route('PUT', `${G}/types/:kind`, (m, _p, body) => {
    const guild = member(m[1] ?? '')
    set(choices, adjustable(m[2] ?? '').kind, body)
    return settings(guild)
  })
  route('PUT', `${G}/silence`, (m, _p, body) => {
    const guild = member(m[1] ?? '')
    const { start, end } = body as QuietHoursView
    const problem = quietError(start, end)
    if (problem) throw fail(422, problem)
    quiet = { start, end }
    return settings(guild)
  })
  route('DELETE', `${G}/silence`, (m) => {
    const guild = member(m[1] ?? '')
    quiet = null
    return settings(guild)
  })
  route('PUT', `${G}/defauts/:kind`, (m, _p, body) => {
    const guild = requireGuild(m[1] ?? '', 'notifications.defauts')
    set(defaults, adjustable(m[2] ?? '').kind, body)
    return settings(guild)
  })
}
