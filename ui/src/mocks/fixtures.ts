// Données de maquette : un clan ROB RUN fictif, généré de façon déterministe (mêmes données à chaque chargement).

import type {
  GuildAccess,
  JournalEntry,
  Level,
  LogEntry,
  MemberRef,
  Perm,
  PermissionsResponse,
  Role,
  TicketRow,
  TicketStatus,
} from '@/api/types'

// ---------------------------------------------------------------------------
// Outils

const mulberry32 = (seed: number) => {
  let state = seed
  return () => {
    // Addition modulo 2^32 (entier signé 32 bits), comme `| 0`.
    state = Math.imul(state + 0x6d_2b_79_f5, 1)
    let t = Math.imul(state ^ (state >>> 15), 1 | state)
    t ^= t + Math.imul(t ^ (t >>> 7), 61 | t)
    return ((t ^ (t >>> 14)) >>> 0) / 4_294_967_296
  }
}

export const random = mulberry32(20_261_019)

export const pick = <T>(items: readonly T[]): T => {
  const item = items[Math.floor(random() * items.length)]
  if (item === undefined) throw new Error('liste vide')
  return item
}

export const int = (min: number, max: number): number => Math.floor(min + random() * (max - min + 1))

const DAY = 86_400_000
export const NOW = Date.now()

/** Instant ISO il y a `days` jours (fraction possible), heure de soirée. */
export const daysAgo = (days: number, hour = int(17, 23), minute = int(0, 59)): string => {
  const date = new Date(NOW - Math.floor(days) * DAY)
  date.setUTCHours(hour - 2, minute, int(0, 59), 0)
  if (date.getTime() > NOW) date.setTime(NOW - int(10, 600) * 60_000)
  return date.toISOString()
}

/** Jour `YYYY-MM-DD` (heure de Paris) d'un instant. */
export const parisDay = (iso: string | number): string =>
  new Intl.DateTimeFormat('en-CA', { timeZone: 'Europe/Paris' }).format(new Date(iso))

/** Lundi (jour de Paris) de la semaine d'un jour `YYYY-MM-DD`. */
export const mondayOf = (day: string): string => {
  const date = new Date(`${day}T12:00:00Z`)
  const weekday = (date.getUTCDay() + 6) % 7
  return new Date(date.getTime() - weekday * DAY).toISOString().slice(0, 10)
}

export const addDays = (day: string, days: number): string =>
  new Date(new Date(`${day}T12:00:00Z`).getTime() + days * DAY).toISOString().slice(0, 10)

let counter = 1
export const nextId = (): string => {
  counter += 1
  return `${1_300_000_000_000_000_000n + BigInt(counter * 7919)}`
}

// ---------------------------------------------------------------------------
// Membres et serveurs

const NAMES = [
  'Kestrel',
  'Mira',
  'Brakk',
  'Sacha',
  'Volt',
  'Nyx',
  'Raptor',
  'Jade',
  'Toxic',
  'Pixel',
  'Orion',
  'Lune',
  'Gravel',
  'Ember',
  'Fennec',
  'Saphir',
  'Dagger',
  'Hiver',
] as const

export const MEMBERS: MemberRef[] = NAMES.map((name, index) => ({
  id: `${3_120_000_000_000_000_000n + BigInt(index * 104_729 + 17)}`,
  name,
  avatarUrl: null,
}))

export const member = (index: number): MemberRef => {
  const found = MEMBERS[index % MEMBERS.length]
  if (!found) throw new Error('membre absent')
  return found
}

export const ME = member(0)

export const GUILD_ID = '1187000000000000042'
export const GUILD_B_ID = '1187000000000000077'

export const ROLES: Role[] = [
  { id: '1188000000000000001', name: 'Lead', color: 0xc0_39_2b },
  { id: '1188000000000000002', name: 'Lieutenant', color: 0xe6_7e_22 },
  { id: '1188000000000000004', name: 'Soldat', color: 0x34_98_db },
  { id: '1188000000000000006', name: 'Streamer', color: 0x9b_59_b6 },
  { id: '1188000000000000007', name: 'Bot', color: null },
]

export const role = (name: string): Role => {
  const found = ROLES.find((item) => item.name === name)
  if (!found) throw new Error(`rôle ${name}`)
  return found
}

export const ALL_PERMS: Perm[] = [
  'membre.fiche',
  'site.stats',
  'site.journal',
  'steam.voir',
  'steam.lier_autrui',
  'cycle.voter',
  'cycle.objectifs',
  'cycle.gerer',
  'equipe.rejoindre',
  'equipe.gerer',
  'vocal.creer',
  'op.repondre',
  'op.creer',
  'op.assiduite',
  'raid.alerter',
  'raid.gerer',
  'ticket.candidature',
  'cible.voir',
  'cible.gerer',
  'clan.voir',
  'clan.gerer',
  'clan.statut',
  'minuteur.utiliser',
  'minuteur.regler',
  'mates.chercher',
  'mates.gerer',
  'notifications.regler',
  'notifications.defauts',
  'sanction.voir',
  'sanction.gerer',
  'encyclopedie.consulter',
  'encyclopedie.modifier',
  'bonplan.proposer',
  'bonplan.valider',
  'annonces.voir',
  'annonces.gerer',
  'stats.voir',
  'stats.declarer',
  'stats.gerer',
  'site.page_publique',
  'accueil.regler',
  'annonces.publier',
  'infos.regler',
  'raid.districts',
]

export const GUILDS: GuildAccess[] = [
  { id: GUILD_ID, name: 'ROB RUN', iconUrl: null, isAdmin: true, inGroup: true, perms: ALL_PERMS },
  {
    id: GUILD_B_ID,
    name: 'ROB RUN · Académie',
    iconUrl: null,
    isAdmin: false,
    inGroup: true,
    perms: ['steam.voir', 'cycle.voter', 'equipe.rejoindre', 'vocal.creer', 'op.repondre'],
  },
]

// ---------------------------------------------------------------------------
// Permissions

type ActionDef = { key: Perm; module: string; label: string; defaultLevel: Level; strict: boolean }

const action = (key: Perm, module: string, label: string, defaultLevel: Level): ActionDef => ({
  key,
  module,
  label,
  defaultLevel,
  strict: false,
})

/** Action stricte : seuls les rôles comptent, « Gérer le serveur » n'y donne pas accès. */
const strict = (def: ActionDef): ActionDef => ({ ...def, strict: true })

export const ACTIONS: ActionDef[] = [
  action('membre.fiche', 'Membres', "Fiche d'un autre membre", 'grade'),
  action('site.stats', 'Site', 'Statistiques du serveur sur le site', 'admin'),
  action('site.journal', 'Site', 'Journal du staff sur le site', 'admin'),
  action('steam.voir', 'Steam', 'Voir qui est en jeu, les comptes liés et le temps de jeu', 'membre'),
  action('steam.lier_autrui', 'Steam', "Lier ou délier le compte Steam d'un autre membre", 'lead'),
  action('cycle.voter', 'Cycles', 'Proposer un serveur de jeu et voter pour le prochain', 'membre'),
  action('cycle.objectifs', 'Cycles', 'Fixer les objectifs du jour', 'grade'),
  action('cycle.gerer', 'Cycles', 'Déclarer le serveur du clan, corriger le wipe, clore un cycle', 'lead'),
  action('equipe.rejoindre', 'Équipes', "Créer, rejoindre et quitter une équipe, s'inscrire à la réserve", 'membre'),
  action('equipe.gerer', 'Équipes', 'Gérer toutes les équipes (compléter, supprimer, nommer le capitaine)', 'lead'),
  action('vocal.creer', 'Vocaux', 'Ouvrir un vocal à la demande', 'membre'),
  action('op.repondre', 'Ops', 'Voir les ops, y répondre et déclarer ses absences', 'membre'),
  action('op.creer', 'Ops', 'Créer, clore ou annuler une op', 'grade'),
  action('op.assiduite', 'Ops', "Voir l'assiduité et les absences de tous les membres", 'grade'),
  action(
    'raid.alerter',
    'Alerte raid',
    "Voir les bases, déclarer celle de son équipe, alerter, répondre « J'arrive »",
    'membre',
  ),
  action(
    'raid.gerer',
    'Alerte raid',
    'Corriger toute base, clore toute alerte, passer outre le délai anti-abus',
    'grade',
  ),
  action('ticket.candidature', 'Tickets', 'Accepter ou refuser une candidature', 'lead'),
  strict(
    action(
      'cible.voir',
      'Cibles de raid',
      'Voir les cibles et la galerie, en proposer, voter, modifier les siennes',
      'membre',
    ),
  ),
  strict(action('cible.gerer', 'Cibles de raid', 'Modifier toute cible et son statut, exporter les cibles', 'grade')),
  action(
    'clan.voir',
    'Clans adverses',
    "Voir les clans adverses, les notes du staff et l'historique des affrontements",
    'membre',
  ),
  action(
    'clan.gerer',
    'Clans adverses',
    'Ajouter ou modifier un clan, écrire ou retirer une note, noter un affrontement',
    'grade',
  ),
  action(
    'clan.statut',
    'Clans adverses',
    "Changer le statut d'un clan (allié, trêve, neutre, hostile), supprimer sa fiche",
    'lead',
  ),
  action(
    'minuteur.utiliser',
    'Minuteurs',
    'Lancer ses minuteurs, mémoriser ses améliorations, voir le tableau du clan',
    'membre',
  ),
  action('minuteur.regler', 'Minuteurs', 'Modifier les durées de référence des minuteurs du serveur', 'lead'),
  action(
    'mates.chercher',
    'Recherche de mates',
    "Chercher des mates, rejoindre un groupe, s'abonner aux activités",
    'membre',
  ),
  action('mates.gerer', 'Recherche de mates', 'Clore toute recherche de mates', 'grade'),
  action(
    'notifications.regler',
    'Notifications',
    'Régler ses notifications personnelles et ses heures de silence',
    'membre',
  ),
  action('notifications.defauts', 'Notifications', 'Fixer les notifications par défaut du serveur', 'lead'),
  action('sanction.voir', 'Sanctions', "Voir l'historique des sanctions (le rôle Modo y donne aussi accès)", 'lead'),
  action(
    'sanction.gerer',
    'Sanctions',
    'Avertir un membre, noter un fait, lever une sanction (rôle Modo aussi)',
    'lead',
  ),
  action('encyclopedie.consulter', 'Encyclopédie', "Consulter l'encyclopédie et ses calculateurs", 'membre'),
  action('encyclopedie.modifier', 'Encyclopédie', "Corriger les fiches et le barème de l'encyclopédie", 'grade'),
  action('bonplan.proposer', 'Bons plans', 'Voir les bons plans, en proposer, voter pour les plus utiles', 'membre'),
  action('bonplan.valider', 'Bons plans', 'Valider, refuser ou retirer un bon plan', 'grade'),
  action('annonces.voir', 'Annonces', 'Voir les annonces Steam du jeu et leur historique', 'membre'),
  action('annonces.gerer', 'Annonces', "Rédiger le résumé d'une annonce, vérifier Steam sans attendre", 'lead'),
  action('stats.voir', 'Stats', 'Voir les classements, les distinctions et les résultats du clan', 'membre'),
  action('stats.declarer', 'Stats', 'Déclarer ses années de prison du cycle', 'membre'),
  action('stats.gerer', 'Stats', 'Corriger les années de prison déclarées par un autre membre', 'grade'),
  action('site.page_publique', 'Site', 'Activer et rédiger la page publique du clan', 'admin'),
  action('accueil.regler', 'Accueil', 'Régler les messages de bienvenue et de départ du serveur', 'admin'),
  action('annonces.publier', 'Annonces', 'Publier une annonce du staff dans un salon, au nom du bot', 'lead'),
  action(
    'infos.regler',
    "Panneaux d'information",
    "Rédiger le règlement, l'aide et le recrutement, ouvrir ou fermer le recrutement, voir qui a accepté le règlement",
    'admin',
  ),
  strict(
    action(
      'raid.districts',
      'Alerte raid',
      "Corriger le nom ou le niveau d'un district, fusionner un doublon, le retirer",
      'lead',
    ),
  ),
]

export const permissionLevels = new Map<Perm, Level>([['site.stats', 'lead']])

export const permissionRoles: { memberRoleId: string | null } = { memberRoleId: role('Soldat').id }

export const permissionsResponse = (): PermissionsResponse => ({
  roles: {
    member: ROLES.find((item) => item.id === permissionRoles.memberRoleId) ?? null,
    grade: role('Lieutenant'),
    lead: role('Lead'),
  },
  guildRoles: ROLES,
  actions: ACTIONS.map((item) => ({ ...item, level: permissionLevels.get(item.key) ?? item.defaultLevel })),
})

// ---------------------------------------------------------------------------
// Journal du staff

export const JOURNAL_ACTIONS: { key: string; label: string }[] = [
  { key: 'config', label: '⚙️ Configuration modifiée' },
  { key: 'steam.link', label: '🔗 Compte Steam lié pour un membre' },
  { key: 'steam.unlink', label: '🔗 Compte Steam délié pour un membre' },
  { key: 'cycle.open', label: '🗓️ Cycle ouvert' },
  { key: 'cycle.update', label: '🗓️ Cycle modifié' },
  { key: 'cycle.close', label: '🏁 Cycle clôturé' },
  { key: 'equipe.edit', label: '👥 Équipe modifiée par le staff' },
  { key: 'equipe.autofill', label: '🧩 Équipes complétées automatiquement' },
  { key: 'candidature.accept', label: '✅ Candidature acceptée' },
  { key: 'candidature.refuse', label: '❌ Candidature refusée' },
]

const SERVERS = ['EU-0 1810', 'EU-1 0422', 'EU-0 2203', 'EU-2 0917']

const DETAILS: Record<string, () => string> = {
  config: () => '<p><strong>cycle</strong> — salon_panneau: #serveur-du-clan</p>',
  'steam.link': () => '<p>Profil <code>steamcommunity.com/id/raptor</code> (liaison de secours).</p>',
  'steam.unlink': () => '<p>Compte délié à sa demande ; temps de jeu effacé.</p>',
  'cycle.open': () => `<p>Serveur <strong>${pick(SERVERS)}</strong> · wipe calculé (ouverture + 7 jours).</p>`,
  'cycle.update': () => '<p>Wipe corrigé à la main : <strong>jeudi 20 h</strong>.</p>',
  'cycle.close': () => `<p>Serveur <strong>${pick(SERVERS)}</strong> clos après le wipe.</p>`,
  'equipe.edit': () => '<p>Équipe <strong>Les Vautours</strong> renommée.</p>',
  'equipe.autofill': () => '<p>3 membres de la réserve placés.</p>',
  'candidature.accept': () => '<p>Rôle Soldat donné ; message de bienvenue envoyé.</p>',
  'candidature.refuse': () => '<p>Ticket #42 : candidature refusée.</p>',
}

export const JOURNAL: JournalEntry[] = Array.from({ length: 58 }, (_, index) => {
  const entry = pick(JOURNAL_ACTIONS)
  const withTarget = ['steam.link', 'steam.unlink', 'candidature.accept', 'candidature.refuse'].includes(entry.key)
  return {
    id: nextId(),
    at: daysAgo(index * 1.1),
    actor: member(int(0, 2)),
    action: entry.key,
    label: entry.label,
    target: withTarget ? member(int(3, 17)) : null,
    detailsHtml: DETAILS[entry.key]?.() ?? '',
  }
})

// ---------------------------------------------------------------------------
// Tickets

const TICKET_USERS = ['Elodie', 'Karim_RP', 'Mathéo.B', 'Lou', 'Rayan', 'Clara M.', 'Nathan', 'Zoé', 'Ilyes', 'Margaux']
const STAFF = ['Marco', 'Inès', 'Hugo', 'Sacha']

export const TICKETS: TicketRow[] = Array.from({ length: 63 }, (_, index) => {
  const status: TicketStatus = index < 4 ? 'OPEN' : index === 5 ? 'SUSPENDED' : 'CLOSED'
  return {
    id: `${1_296_000_000_000_000_000n + BigInt(index * 3301)}`,
    number: 512 - index,
    user: { id: `${4_100_000_000_000_000_000n + BigInt(index * 97)}`, name: pick(TICKET_USERS) },
    status,
    openedAt: daysAgo(index * 0.9, int(9, 23)),
    exchanges: status === 'OPEN' && index === 0 ? 1 : int(2, 24),
    claimedBy: random() < 0.6 ? pick(STAFF) : null,
  }
})

const CAPTURE =
  "data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='320' height='180'%3E%3Crect width='320' height='180' fill='%23313338'/%3E%3Crect x='16' y='16' width='120' height='12' rx='6' fill='%235865f2'/%3E%3Crect x='16' y='44' width='260' height='10' rx='5' fill='%23949ba4'/%3E%3Crect x='16' y='64' width='200' height='10' rx='5' fill='%23949ba4'/%3E%3Ctext x='16' y='150' fill='%23f23f43' font-family='sans-serif' font-size='16'%3EAcc%C3%A8s refus%C3%A9 au salon%3C/text%3E%3C/svg%3E"

export const ticketLogEntries = (openedAt: string): LogEntry[] => {
  const start = new Date(openedAt).getTime()
  const at = (minutes: number) => new Date(start + minutes * 60_000).toISOString()
  const entry = (
    partial: Partial<LogEntry> & Pick<LogEntry, 'kind' | 'author' | 'bodyHtml'>,
    minutes: number,
  ): LogEntry => ({
    id: nextId(),
    newDay: false,
    role: null,
    badge: null,
    number: null,
    at: at(minutes),
    monospace: false,
    edit: null,
    images: [],
    files: [],
    embeds: null,
    technical: `message ${nextId()} · auteur ${nextId()}`,
    ...partial,
  })
  const entries: LogEntry[] = [
    entry(
      {
        kind: 'system',
        author: 'Modmail',
        badge: 'Bot',
        bodyHtml:
          'ACCOUNT AGE <strong>3 years, 2 months</strong>, ID <strong>106391128718245888</strong><br>NICKNAME <strong>Elodie</strong>, JOINED <strong>8 months</strong> ago',
        newDay: true,
      },
      0,
    ),
    entry(
      {
        kind: 'user',
        author: 'Elodie',
        badge: 'Utilisateur',
        bodyHtml:
          'Bonjour, je n’arrive plus à accéder au salon <span class="mention">#planque-du-port</span> depuis hier soir.',
      },
      1,
    ),
    entry(
      {
        kind: 'staff',
        author: 'Marco',
        role: 'Modération',
        badge: 'Staff',
        number: 1,
        bodyHtml:
          'Bonjour ! Peux-tu nous envoyer une capture ? Règlement : <a href="https://example.com/regles" target="_blank" rel="noopener noreferrer">https://example.com/regles</a>',
      },
      4,
    ),
    entry(
      {
        kind: 'user',
        author: 'Elodie',
        badge: 'Utilisateur',
        bodyHtml: 'Voilà la capture 👇',
        images: [CAPTURE],
        files: [{ url: '#rapport.pdf', name: 'rapport.pdf' }],
      },
      6,
    ),
    entry(
      {
        kind: 'user',
        author: 'Elodie',
        badge: 'Utilisateur',
        bodyHtml: `<h3>Récapitulatif</h3><blockquote><p>Rôle perdu <strong>pendant la maintenance</strong> du <time class="timestamp" datetime="${at(
          -60 * 20,
        )}" data-local data-format="D"></time> (<time class="timestamp" datetime="${at(
          -60 * 20,
        )}" data-local data-format="R"></time>)</p></blockquote><ul><li>pseudo <code>Elodie#0001</code></li><li><s>ancien</s> <u>nouveau</u> <span class="spoiler" tabindex="0">mot de passe du coffre</span></li></ul><p class="subtext">envoyé depuis mobile</p>`,
      },
      7,
    ),
    entry(
      {
        kind: 'internal',
        author: 'Marco',
        badge: 'Note interne',
        bodyHtml: 'Vu, c’est le rôle qui a sauté pendant la maintenance. Je regarde demain.',
      },
      9,
    ),
    entry({ kind: 'command', author: 'Marco', badge: 'Commande', bodyHtml: '!close 12h', monospace: true }, 10),
    entry(
      {
        kind: 'system',
        author: 'Marco',
        badge: 'Réponse modifiée',
        bodyHtml: '',
        newDay: true,
        edit: { beforeHtml: 'On regarde ça demain.', afterHtml: 'On regarde ça ce matin, merci de ta patience !' },
      },
      60 * 11,
    ),
    entry(
      {
        kind: 'staff',
        author: 'Inès',
        role: 'Administration',
        badge: 'Staff · anonyme',
        number: 2,
        bodyHtml: 'C’est corrigé : tu as de nouveau le rôle <span class="mention">@Membre</span>. Bon jeu !',
        embeds: 'Embed : « Rôle rétabli » — Membre',
      },
      60 * 11 + 12,
    ),
    entry({ kind: 'danger', author: 'Marco', badge: 'Réponse supprimée', bodyHtml: 'Test, à ignorer.' }, 60 * 11 + 14),
    entry({ kind: 'system', author: 'Modmail', badge: 'Bot', bodyHtml: 'Closing thread…' }, 60 * 11 + 30),
  ]
  return entries
}
