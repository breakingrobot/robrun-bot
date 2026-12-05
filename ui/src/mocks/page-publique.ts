// Maquette de la page publique : réglages en mémoire, lecture publique (404 tant qu'elle est désactivée).

import type { GuildAccess, Perm, PublicPage, PublicPageSettings, PublicPageUpdate } from '@/api/types'
import { checkPublicPage, previewOf } from '@/lib/page-publique'

import { GUILDS, ME, NOW } from './fixtures'

type Route = (
  method: string,
  pattern: string,
  handler: (m: string[], p: URLSearchParams, body: unknown) => unknown,
) => void

export type PublicPageDeps = {
  route: Route
  requireGuild: (guildId: string, perm?: Perm | 'admin') => GuildAccess
  fail: (status: number, message: string) => Error
}

const G = '/api/guilds/:g'
/** Premier paramètre de l'adresse (serveur). */
const at = (match: string[]) => decodeURIComponent(match[1] ?? '')

const settings = new Map<string, PublicPageSettings>()

const base = (guild: GuildAccess): PublicPageSettings => ({
  enabled: false,
  name: '',
  logoUrl: '',
  text: '',
  showHeadcount: true,
  applyUrl: '',
  guildName: guild.name,
  guildIconUrl: guild.iconUrl,
  headcount: 24,
  publicPath: `/clan/${guild.id}`,
  updatedAt: null,
  updatedBy: null,
})

const current = (guild: GuildAccess) => settings.get(guild.id) ?? base(guild)

export const registerPublicPageRoutes = ({ route, requireGuild, fail }: PublicPageDeps) => {
  route('GET', '/api/public/:g', (m): PublicPage => {
    const guild = GUILDS.find((candidate) => candidate.id === at(m))
    const page = guild && settings.get(guild.id)
    if (!page?.enabled) throw fail(404, "Cette page n'existe pas ou n'est pas publiée.")
    return previewOf(page)
  })
  route('GET', `${G}/page-publique`, (m) => current(requireGuild(at(m), 'site.page_publique')))
  route('PUT', `${G}/page-publique`, (m, _p, body) => {
    const guild = requireGuild(at(m), 'site.page_publique')
    if (!guild.inGroup) throw fail(422, "Tu n'as pas le rôle membre du clan : rien n'est enregistré à ton nom.")
    const checked = checkPublicPage(body as PublicPageUpdate)
    if (!checked.ok) throw fail(422, checked.error)
    const saved = {
      ...current(guild),
      ...checked.value,
      updatedAt: new Date(NOW).toISOString(),
      updatedBy: ME,
    }
    settings.set(guild.id, saved)
    return saved
  })
}
