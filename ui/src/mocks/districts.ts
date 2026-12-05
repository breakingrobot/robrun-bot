// Maquette des districts nommés : référentiel du serveur partagé par les bases et les cibles. Règles du bot
// reprises à l'essentiel (district connu : niveau fixe ; nouveau : niveau demandé ; correction et fusion par le
// staff ; retrait d'un district inutilisé). Seul « Fall Rock » vient du jeu ; l'autre nom est un exemple.

import type { DistrictCorrection, DistrictInput, DistrictList, DistrictView, GuildAccess, Perm } from '@/api/types'
import { checkDistrict, findDistrict, readDistrict, tierLabel } from '@/lib/districts'

import { ME, nextId } from './fixtures'

type Route = (
  method: string,
  pattern: string,
  handler: (m: string[], p: URLSearchParams, body: unknown) => unknown,
) => void

/** Ce qui pointe vers un district (base, cible). */
export type DistrictHolder = { district: DistrictView | null }

export type DistrictsDeps = {
  route: Route
  requireGuild: (guildId: string, perm?: Perm | 'admin') => GuildAccess
  fail: (status: number, message: string) => Error
  bases: () => DistrictHolder[]
  cibles: () => DistrictHolder[]
}

const district = (name: string, tier: number): DistrictView => ({
  id: nextId(),
  name,
  tier,
  label: `${name} ${tierLabel(tier)}`,
})

export const DISTRICTS: DistrictView[] = [district('Fall Rock', 2), district('Exemple Nord', 1)]

/** « Fall Rock T2 · colonie 12 », ou l'ancien libellé numéroté. */
export const placeLabel = (where: DistrictView | null, colony: number, legacy = 3) =>
  `${where ? where.label : `District ${legacy}`} · colonie ${colony}`

/** District d'une déclaration : celui du référentiel, ou un nouveau ajouté avec son niveau. */
export const resolveDistrict = (
  raw: string,
  tier: number | null | undefined,
): { ok: true; value: DistrictView } | { ok: false; error: string } => {
  const checked = checkDistrict({ district: raw, tier: tier ? String(tier) : '' }, DISTRICTS)
  if (!checked.ok) return checked
  const found = findDistrict(checked.value.district, DISTRICTS)
  if (found) return { ok: true, value: found }
  const added = district(checked.value.district, checked.value.tier ?? 1)
  DISTRICTS.push(added)
  return { ok: true, value: added }
}

export const registerDistrictsRoutes = ({ route, requireGuild, fail, bases, cibles }: DistrictsDeps) => {
  const G = '/api/guilds/:g/raid/districts'
  const using = (id: string) => ({
    bases: bases().filter((h) => h.district?.id === id),
    cibles: cibles().filter((h) => h.district?.id === id),
  })
  const find = (raw: string) => {
    const found = DISTRICTS.find((d) => d.id === decodeURIComponent(raw))
    if (!found) {
      throw fail(404, "Ce district n'existe pas (ou plus) sur ce serveur : choisis-le dans la liste proposée.")
    }
    return found
  }
  route('GET', G, (m): DistrictList => {
    const guild = requireGuild(m[1] ?? '')
    if (!guild.perms.includes('raid.alerter') && !guild.perms.includes('cible.voir')) {
      throw fail(403, 'Il te faut le droit « raid.alerter » ou « cible.voir ».')
    }
    const canManage = guild.perms.includes('raid.districts')
    const seesCibles = guild.perms.includes('cible.voir')
    return {
      districts: DISTRICTS.toSorted((a, b) => a.name.localeCompare(b.name)).map((d) => ({
        ...d,
        bases: using(d.id).bases.length,
        cibles: seesCibles ? using(d.id).cibles.length : null,
        createdBy: canManage ? ME : null,
      })),
      canManage,
    }
  })
  route('PUT', `${G}/:district`, (m, _p, body): DistrictCorrection => {
    requireGuild(m[1] ?? '', 'raid.districts')
    const current = find(m[2] ?? '')
    const input = body as DistrictInput
    const { name } = readDistrict(input.name)
    if (name === '') throw fail(422, 'Indique le district tel qu’il s’affiche en jeu, par exemple « Fall Rock T2 ».')
    // Fusion : le district qui existait garde son nom, et son niveau sauf niveau donné.
    const twin = DISTRICTS.find((d) => d.id !== current.id && findDistrict(name, [d]))
    const target = twin ?? current
    const [kept, tier] = [twin ? twin.name : name, input.tier ?? target.tier]
    if (!twin && kept === current.name && tier === current.tier) {
      return { district: current, merged: false, changed: false }
    }
    if (twin) {
      const { bases: b, cibles: c } = using(current.id)
      for (const holder of [...b, ...c]) holder.district = twin
      DISTRICTS.splice(DISTRICTS.indexOf(current), 1)
    }
    Object.assign(target, { name: kept, tier, label: `${kept} ${tierLabel(tier)}` })
    return { district: target, merged: twin !== undefined, changed: true }
  })
  route('DELETE', `${G}/:district`, (m) => {
    requireGuild(m[1] ?? '', 'raid.districts')
    const current = find(m[2] ?? '')
    const { bases: b, cibles: c } = using(current.id)
    if (b.length + c.length > 0) {
      throw fail(
        409,
        `${current.label} sert encore (${b.length} base(s), ${c.length} cible(s)) : corrige plutôt son nom ; celui d'un autre district les fusionne.`,
      )
    }
    DISTRICTS.splice(DISTRICTS.indexOf(current), 1)
    return null
  })
}
