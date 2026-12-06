// Mise à jour en direct : sujet reçu du flux SSE du serveur → requêtes TanStack Query à recharger.
//
// Les clés des requêtes d'un serveur commencent toutes par `['guild', guildId, <domaine>, …]`
// (src/api/queries.ts) : un sujet invalide les domaines qu'il touche, quels que soient les filtres
// ou la page. Une nouvelle page d'un serveur range ses requêtes sous son domaine (`cycles`,
// `equipes`…) et l'ajoute ici au sujet qui la concerne.

import type { QueryKey } from '@tanstack/react-query'

import type { LiveTopic } from '@/api/types-site'

/** `*` : des changements ont été perdus (connexion lente ou reprise), tout recharger. */
export type LiveMessage = LiveTopic | '*'

export const LIVE_TOPICS: readonly LiveTopic[] = [
  'equipes',
  'vocaux',
  'cycles',
  'steam',
  'journal',
  'config',
  'ops',
  'raid',
  'cibles',
  'clans',
  'minuteurs',
  'mates',
  'sanctions',
  'encyclopedie',
  'bonsplans',
  'annonces',
  'infos',
]

/** Domaines (`['guild', id, …domaine]`) rechargés pour chaque sujet. */
export const TOPIC_DOMAINS: Record<LiveTopic, readonly (readonly string[])[]> = {
  // Les équipes apparaissent sur l'accueil (équipes en jeu), les fiches et le détail d'un cycle.
  equipes: [['equipes'], ['accueil'], ['membres'], ['cycles', 'detail']],
  // Qui est en vocal, sur l'accueil.
  vocaux: [['accueil']],
  // Les classements suivent aussi les cycles (années de prison déclarées, clôture), les ops et les alertes.
  cycles: [['cycles'], ['accueil'], ['equipes'], ['stats']],
  // Présence Steam : qui est en jeu, temps de jeu, carte de chaleur, trios en jeu ; temps total relevé sur Steam
  // (fiche d'un membre, classement « Temps total Steam »). Les sessions font aussi le classement du temps de jeu.
  steam: [['accueil'], ['membres'], ['activite'], ['equipes'], ['cycles', 'detail'], ['stats']],
  journal: [['journal']],
  // Les défauts des notifications sont des réglages du serveur.
  config: [['config'], ['permissions'], ['health'], ['notifications']],
  // Ops, réponses et absences (la composition suit les équipes : le bot publie aussi ce sujet) ; une op close
  // peut entrer dans l'historique d'un clan.
  ops: [['ops'], ['clans'], ['stats']],
  // Bases, alertes et défenseurs (le bot le publie aussi quand les équipes changent).
  raid: [['raid'], ['clans'], ['stats']],
  // Cibles, statuts et intérêts (une op née d'une cible est publiée sous « ops ») ; une cible peut ajouter ou
  // retirer un district.
  cibles: [['cibles'], ['raid', 'districts']],
  // Fiches, notes et affrontements des clans adverses (une alerte raid close peut en ajouter un).
  clans: [['clans']],
  // Minuteurs du clan, améliorations et durées de référence.
  minuteurs: [['minuteurs']],
  // Recherches, places et abonnements.
  mates: [['mates']],
  // Avertissements, notes et levées.
  sanctions: [['sanctions']],
  // Fiches et barème corrigés sur le site.
  encyclopedie: [['encyclopedie']],
  // Bons plans : propositions, relecture, votes.
  bonsplans: [['bonsplans']],
  // Annonces relevées, publiées ou résumées.
  annonces: [['annonces']],
  // Textes, salons et acceptations des panneaux d'information.
  infos: [['infos']],
}

export const isLiveMessage = (value: string): value is LiveMessage =>
  value === '*' || LIVE_TOPICS.some((topic) => topic === value)

/** Clés à invalider pour un message du flux. */
export const queryKeysFor = (guildId: string, message: LiveMessage): QueryKey[] => {
  // Tout le serveur, et la session : les droits ont pu changer pendant la coupure.
  if (message === '*') return [['guild', guildId], ['me']]
  const keys: QueryKey[] = TOPIC_DOMAINS[message].map((domain) => ['guild', guildId, ...domain])
  // Permissions modifiées : les pages ouvertes au compte aussi.
  if (message === 'config') keys.push(['me'])
  return keys
}

/** Attente avant la reconnexion n° `attempt` (0 = première) : exponentielle, plafonnée à 30 s, avec gigue. */
export const reconnectDelay = (attempt: number, random: () => number = Math.random): number =>
  Math.round(Math.min(30_000, 1000 * 2 ** attempt) * (0.5 + random() / 2))
