/**
 * Contrat de l'API JSON du bot (`/api/*`), source de vérité partagée par le
 * serveur Rust (src/web/api) et l'interface React.
 *
 * Conventions
 * - JSON en camelCase ; le serveur sérialise avec `#[serde(rename_all = "camelCase")]`.
 * - Dates et heures : chaînes ISO 8601 UTC (`2026-10-18T17:20:13Z`), affichées
 *   dans le fuseau du lecteur. Jours (filtres, séries) : `YYYY-MM-DD`, jour de Paris.
 * - Durées : secondes entières (temps de jeu, compte à rebours du wipe).
 * - Identifiants Discord : chaînes (snowflakes > 2^53).
 * - Pagination : `?page=` (1 = première page) → `Page<T>`.
 * - Erreurs : statut HTTP + `ApiError`. 401 = pas connecté (`loginUrl` fourni),
 *   403 = pas le niveau requis, 404 = introuvable, 400/422 = saisie refusée
 *   (`error` lisible, en français, affichable tel quel).
 * - Écritures (POST/PUT/PATCH/DELETE) : corps JSON, en-têtes obligatoires
 *   `Content-Type: application/json` et `X-Requested-With: fetch` (protection CSRF,
 *   en plus du cookie `SameSite=Lax`). Réponse : l'objet créé ou modifié, ou 204.
 * - Droits : chaque route vérifie la permission indiquée (`Perm`) ; le front s'en
 *   sert seulement pour masquer ce qui serait refusé.
 */

// ---------------------------------------------------------------------------
// Commun

export type ApiError = { error: string; loginUrl?: string }

export type Page<T> = { items: T[]; total: number; page: number; pageSize: number }

/** Membre Discord résolu par le bot (nom affiché sur le serveur). */
export type MemberRef = { id: string; name: string; avatarUrl: string | null }

export type Role = { id: string; name: string; color: number | null }

/** Niveaux de permission, du plus ouvert au plus restreint. */
export type Level = 'membre' | 'grade' | 'lead' | 'admin'

/** Clés d'action (voir src/modules/permissions/mod.rs, macro `perms!`). */
export type Perm =
  | 'membre.fiche'
  | 'site.stats' | 'site.journal'
  | 'steam.voir' | 'steam.lier_autrui'
  | 'cycle.voter' | 'cycle.objectifs' | 'cycle.gerer'
  | 'equipe.rejoindre' | 'equipe.gerer'
  | 'vocal.creer'
  | 'op.repondre' | 'op.creer' | 'op.assiduite'
  | 'raid.alerter' | 'raid.gerer'
  | 'ticket.candidature'
  | 'cible.voir' | 'cible.gerer'
  | 'clan.voir' | 'clan.gerer' | 'clan.statut'
  | 'minuteur.utiliser' | 'minuteur.regler'
  | 'mates.chercher' | 'mates.gerer'
  | 'notifications.regler' | 'notifications.defauts'
  | 'sanction.voir' | 'sanction.gerer'
  | 'encyclopedie.consulter' | 'encyclopedie.modifier'
  | 'bonplan.proposer' | 'bonplan.valider'
  | 'annonces.voir' | 'annonces.gerer'
  | 'stats.voir' | 'stats.declarer' | 'stats.gerer'
  | 'site.page_publique'
  | 'accueil.regler'
  | 'annonces.publier'
  | 'infos.regler'
  | 'raid.districts'

// ---------------------------------------------------------------------------
// Session — GET /api/me (toujours 200, même sans connexion)

export type Me = {
  /** `null` : pas connecté. */
  user: { id: string; name: string; avatarUrl: string | null } | null
  /** Connexion Discord configurée (DISCORD_CLIENT_SECRET + WEB_URL). */
  loginEnabled: boolean
  /** `/login?next=…` à suivre pour se connecter (redirection serveur). */
  loginUrl: string
  /** Staff des tickets (accès à /api/tickets, /api/tickets/staff). */
  tickets: boolean
  guilds: GuildAccess[]
}

export type GuildAccess = {
  id: string
  name: string
  iconUrl: string | null
  /** « Gérer le serveur » : réglages (permissions, état de la configuration, santé). */
  isAdmin: boolean
  /** Membre du clan (rôle Soldat, Lieutenant ou Lead) : seul un membre agit à son nom. */
  inGroup: boolean
  /** Actions autorisées sur ce serveur. */
  perms: Perm[]
}

// ---------------------------------------------------------------------------
// Journal du staff — GET /api/guilds/:g/journal?action&page (Perm `site.journal`)

export type JournalEntry = {
  id: string
  at: string
  actor: MemberRef
  action: string
  label: string
  target: MemberRef | null
  /** Détails rendus (markdown Discord) par le serveur, HTML assaini. */
  detailsHtml: string
}

export type JournalResponse = {
  actions: { key: string; label: string }[]
  list: Page<JournalEntry>
}

// ---------------------------------------------------------------------------
// Permissions — GET /api/guilds/:g/permissions (admin), PUT idem (admin)

export type PermissionsResponse = {
  roles: { member: Role | null; grade: Role | null; lead: Role | null }
  /** Rôles du serveur, pour choisir le rôle membre (le plus haut en premier). */
  guildRoles: Role[]
  actions: {
    key: Perm
    module: string
    label: string
    defaultLevel: Level
    level: Level
    /** Stricte : seuls les rôles comptent (pas « Gérer le serveur »). */
    strict: boolean
  }[]
}

/** Seuls les champs présents changent ; `null` dans `levels` = revenir au défaut. */
export type PermissionsUpdate = {
  memberRoleId?: string | null
  levels?: Partial<Record<Perm, Level | null>>
}

// ---------------------------------------------------------------------------
// État de la configuration — GET /api/guilds/:g/config (admin)

export type ConfigStatus = {
  modules: {
    key: string
    label: string
    /** ok : prêt ; incomplete : il manque quelque chose ; off : module non utilisé. */
    status: 'ok' | 'incomplete' | 'off'
    checks: { label: string; ok: boolean; detail: string | null; /** Commande Discord pour corriger. */ fix: string | null }[]
  }[]
}

// ---------------------------------------------------------------------------
// Tickets (module ticket) — staff des tickets

// GET /api/tickets?q&status&page
export type TicketStatus = 'OPEN' | 'CLOSED' | 'SUSPENDED'

export type TicketRow = {
  id: string
  number: number
  user: { id: string; name: string }
  status: TicketStatus
  openedAt: string
  exchanges: number
  claimedBy: string | null
}

export type TicketsResponse = Page<TicketRow>

// GET /api/tickets/staff
export type TicketStats = {
  open: number
  opened: number
  closed: number
  unanswered: number
  medianFirstResponse: string | null
  staff: { name: string; replies: number; tickets: number; claims: number; firstResponses: number; averageFirstResponse: string | null }[]
}

/**
 * GET /api/logs/:threadId — log d'un ticket. Staff des tickets, ou n'importe qui
 * quand la connexion n'est pas configurée (lien non devinable, comme modmailbot).
 * Texte brut au format modmailbot : GET /logs/:threadId?raw (servi par le bot, hors SPA).
 */
export type TicketLog = {
  number: number
  user: { id: string; name: string }
  status: TicketStatus
  openedAt: string
  counts: { fromUser: number; toUser: number; internal: number }
  rawUrl: string
  entries: LogEntry[]
}

export type LogEntry = {
  id: string
  kind: 'user' | 'staff' | 'internal' | 'command' | 'system' | 'danger'
  /** Premier message d'un nouveau jour (séparateur). */
  newDay: boolean
  author: string
  /** Rôle affiché du staff (réponses). */
  role: string | null
  /** Étiquette : « Anonyme », « Note interne », « Commande », « Supprimé »… */
  badge: string | null
  /** Numéro de réponse du staff (`!edit 3`). */
  number: number | null
  at: string
  /** Markdown Discord rendu par le serveur (mentions résolues), HTML assaini. */
  bodyHtml: string
  monospace: boolean
  edit: { beforeHtml: string; afterHtml: string } | null
  images: string[]
  files: { url: string; name: string }[]
  /** Résumé des embeds, texte. */
  embeds: string | null
  /** Identifiants techniques (vue « détails techniques »). */
  technical: string | null
}

// Cycles, équipes, membres, Steam et carte de chaleur : types-clan.ts.
export type * from './types-clan'
// Ops, réponses, absences et assiduité : types-ops.ts.
export type * from './types-ops'
// Alerte raid : types-raid.ts.
export type * from './types-raid'
// Cibles de raid : types-cibles.ts.
export type * from './types-cibles'
// Clans adverses : types-clans.ts.
export type * from './types-clans'
// Minuteurs de production : types-minuteurs.ts.
export type * from './types-minuteurs'
// Recherche de mates : types-mates.ts.
export type * from './types-mates'

// Notifications personnelles : types-notifications.ts.
export type * from './types-notifications'
// Sanctions : types-sanctions.ts.
export type * from './types-sanctions'
// Encyclopédie : types-encyclopedie.ts.
export type * from './types-encyclopedie'
// Bons plans : types-bonsplans.ts.
export type * from './types-bonsplans'
// Annonces Steam du jeu : types-annonces.ts.
export type * from './types-annonces'
// Classements : types-stats.ts.
export type * from './types-stats'

// Page publique du clan : types-page-publique.ts.
export type * from './types-page-publique'
// Réglages de l'accueil (bienvenue et départs) : types-reglages-accueil.ts.
export type * from './types-reglages-accueil'
// Panneaux d'information : types-infos.ts.
export type * from './types-infos'
