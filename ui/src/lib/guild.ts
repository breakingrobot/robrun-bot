// Pages d'un serveur et droits nécessaires (le serveur vérifie, le front masque seulement).

import type { LucideIcon } from 'lucide-react'
import {
  BookOpen,
  CalendarClock,
  Crosshair,
  Flag,
  Flame,
  Gamepad2,
  Gavel,
  Globe,
  HeartPulse,
  LayoutDashboard,
  Lightbulb,
  Newspaper,
  MonitorPlay,
  Pin,
  ScrollText,
  Settings2,
  Bell,
  ShieldCheck,
  Siren,
  Timer,
  Swords,
  Target,
  Trophy,
  UserRound,
  Users,
} from 'lucide-react'

import type { GuildAccess, Me, Perm } from '@/api/types'

export type GuildPageKey =
  | 'accueil'
  | 'cycles'
  | 'equipes'
  | 'ops'
  | 'raid'
  | 'minuteurs'
  | 'sanctions'
  | 'membres'
  | 'activite'
  | 'fiche'
  | 'journal'
  | 'permissions'
  | 'configuration'
  | 'sante'
  | 'cibles'
  | 'clans'
  | 'mates'
  | 'notifications'
  | 'encyclopedie'
  | 'bonsplans'
  | 'annonces'
  | 'classements'
  | 'guerre'
  | 'page-publique'
  | 'infos'

/** Routes d'un serveur sans autre paramètre que `guildId` (la fiche est traitée à part). */
export type GuildPagePath =
  | '/serveurs/$guildId'
  | '/serveurs/$guildId/cycles'
  | '/serveurs/$guildId/equipes'
  | '/serveurs/$guildId/ops'
  | '/serveurs/$guildId/raid'
  | '/serveurs/$guildId/minuteurs'
  | '/serveurs/$guildId/sanctions'
  | '/serveurs/$guildId/membres'
  | '/serveurs/$guildId/activite'
  | '/serveurs/$guildId/journal'
  | '/serveurs/$guildId/permissions'
  | '/serveurs/$guildId/configuration'
  | '/serveurs/$guildId/sante'
  | '/serveurs/$guildId/cibles'
  | '/serveurs/$guildId/clans'
  | '/serveurs/$guildId/mates'
  | '/serveurs/$guildId/notifications'
  | '/serveurs/$guildId/encyclopedie'
  | '/serveurs/$guildId/bons-plans'
  | '/serveurs/$guildId/annonces'
  | '/serveurs/$guildId/classements'
  | '/serveurs/$guildId/guerre'
  | '/serveurs/$guildId/page-publique'
  | '/serveurs/$guildId/infos'

export type GuildPage = {
  key: GuildPageKey
  label: string
  /** `null` : fiche du membre connecté (`/serveurs/$guildId/membres/$userId`). */
  to: GuildPagePath | null
  icon: LucideIcon
  section: 'serveur' | 'reglages'
}

export const GUILD_PAGES: GuildPage[] = [
  { key: 'accueil', label: 'En direct', to: '/serveurs/$guildId', icon: LayoutDashboard, section: 'serveur' },
  { key: 'cycles', label: 'Cycles', to: '/serveurs/$guildId/cycles', icon: CalendarClock, section: 'serveur' },
  { key: 'equipes', label: 'Équipes', to: '/serveurs/$guildId/equipes', icon: Swords, section: 'serveur' },
  { key: 'ops', label: 'Ops', to: '/serveurs/$guildId/ops', icon: Crosshair, section: 'serveur' },
  { key: 'raid', label: 'Alerte raid', to: '/serveurs/$guildId/raid', icon: Siren, section: 'serveur' },
  { key: 'cibles', label: 'Cibles de raid', to: '/serveurs/$guildId/cibles', icon: Target, section: 'serveur' },
  { key: 'clans', label: 'Clans', to: '/serveurs/$guildId/clans', icon: Flag, section: 'serveur' },
  { key: 'minuteurs', label: 'Minuteurs', to: '/serveurs/$guildId/minuteurs', icon: Timer, section: 'serveur' },
  { key: 'mates', label: 'Recherche de mates', to: '/serveurs/$guildId/mates', icon: Gamepad2, section: 'serveur' },
  {
    key: 'notifications',
    label: 'Mes notifications',
    to: '/serveurs/$guildId/notifications',
    icon: Bell,
    section: 'serveur',
  },
  { key: 'sanctions', label: 'Sanctions', to: '/serveurs/$guildId/sanctions', icon: Gavel, section: 'serveur' },
  {
    key: 'encyclopedie',
    label: 'Encyclopédie',
    to: '/serveurs/$guildId/encyclopedie',
    icon: BookOpen,
    section: 'serveur',
  },
  { key: 'bonsplans', label: 'Bons plans', to: '/serveurs/$guildId/bons-plans', icon: Lightbulb, section: 'serveur' },
  { key: 'annonces', label: 'Annonces', to: '/serveurs/$guildId/annonces', icon: Newspaper, section: 'serveur' },
  { key: 'classements', label: 'Classements', to: '/serveurs/$guildId/classements', icon: Trophy, section: 'serveur' },
  { key: 'guerre', label: 'Écran de guerre', to: '/serveurs/$guildId/guerre', icon: MonitorPlay, section: 'serveur' },
  { key: 'membres', label: 'Membres', to: '/serveurs/$guildId/membres', icon: Users, section: 'serveur' },
  { key: 'activite', label: 'Heures de jeu', to: '/serveurs/$guildId/activite', icon: Flame, section: 'serveur' },
  { key: 'fiche', label: 'Ma fiche', to: null, icon: UserRound, section: 'serveur' },
  { key: 'journal', label: 'Journal du staff', to: '/serveurs/$guildId/journal', icon: ScrollText, section: 'serveur' },
  {
    key: 'permissions',
    label: 'Permissions',
    to: '/serveurs/$guildId/permissions',
    icon: ShieldCheck,
    section: 'reglages',
  },
  {
    key: 'configuration',
    label: 'Configuration',
    to: '/serveurs/$guildId/configuration',
    icon: Settings2,
    section: 'reglages',
  },
  { key: 'sante', label: 'Santé', to: '/serveurs/$guildId/sante', icon: HeartPulse, section: 'reglages' },
  {
    key: 'page-publique',
    label: 'Page publique',
    to: '/serveurs/$guildId/page-publique',
    icon: Globe,
    section: 'reglages',
  },
  {
    key: 'infos',
    label: 'Panneaux d’information',
    to: '/serveurs/$guildId/infos',
    icon: Pin,
    section: 'reglages',
  },
]

export const hasPerm = (guild: GuildAccess | undefined, perm: Perm): boolean => guild?.perms.includes(perm) ?? false

/** Données du clan (cycles, équipes) : rang Soldat et plus, ou « Gérer le serveur », comme l'API. */
export const seesClan = (guild: GuildAccess) => guild.inGroup || guild.isAdmin

export const canSeePage = (guild: GuildAccess, key: GuildPageKey): boolean => {
  switch (key) {
    case 'accueil':
    case 'membres':
    case 'activite': {
      return hasPerm(guild, 'steam.voir')
    }
    case 'cycles':
    case 'equipes': {
      return seesClan(guild)
    }
    case 'ops': {
      return hasPerm(guild, 'op.repondre')
    }
    case 'raid': {
      return hasPerm(guild, 'raid.alerter')
    }
    case 'clans': {
      return hasPerm(guild, 'clan.voir')
    }
    case 'minuteurs': {
      return hasPerm(guild, 'minuteur.utiliser')
    }
    case 'fiche': {
      // Sa propre fiche suppose un rang : rien n'est enregistré au nom de quelqu'un hors du clan.
      return guild.inGroup
    }
    case 'journal': {
      return hasPerm(guild, 'site.journal')
    }
    case 'sanctions': {
      // Le rôle Modo compte : l'API le range dans `perms`.
      return hasPerm(guild, 'sanction.voir')
    }
    case 'permissions':
    case 'sante': {
      return guild.isAdmin
    }
    case 'configuration': {
      // L'état des modules est pour les admins ; la section Accueil suit `accueil.regler`.
      return guild.isAdmin || hasPerm(guild, 'accueil.regler')
    }
    case 'cibles': {
      return hasPerm(guild, 'cible.voir')
    }
    case 'mates': {
      return hasPerm(guild, 'mates.chercher')
    }
    case 'notifications': {
      return hasPerm(guild, 'notifications.regler')
    }
    case 'encyclopedie': {
      return hasPerm(guild, 'encyclopedie.consulter')
    }
    case 'bonsplans': {
      return hasPerm(guild, 'bonplan.proposer')
    }
    case 'annonces': {
      return hasPerm(guild, 'annonces.voir')
    }
    case 'classements': {
      return hasPerm(guild, 'stats.voir')
    }
    case 'guerre': {
      return hasPerm(guild, 'op.repondre')
    }
    case 'page-publique': {
      return hasPerm(guild, 'site.page_publique')
    }
    case 'infos': {
      return hasPerm(guild, 'infos.regler')
    }
  }
}

export const visiblePages = (guild: GuildAccess): GuildPage[] =>
  GUILD_PAGES.filter((page) => canSeePage(guild, page.key))

export const findGuild = (me: Me | undefined, guildId: string): GuildAccess | undefined =>
  me?.guilds.find((guild) => guild.id === guildId)
