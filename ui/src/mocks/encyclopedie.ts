// Maquette de l'encyclopédie : fiches de départ (comme l'amorçage du bot), barème, corrections en mémoire.

import type {
  BaremeInput,
  BaremeView,
  EncyclopediePage,
  FicheInput,
  FicheKind,
  FicheView,
  GuildAccess,
  Perm,
} from '@/api/types'

import { ME, nextId, NOW } from './fixtures'

type Route = (
  method: string,
  pattern: string,
  handler: (m: string[], p: URLSearchParams, body: unknown) => unknown,
) => void

export type EncyclopedieDeps = {
  route: Route
  requireGuild: (guildId: string, perm?: Perm | 'admin') => GuildAccess
  fail: (status: number, message: string) => Error
}

const SOURCE = 'Relevé communautaire du 4 décembre 2026 (build du 20 novembre)'
const SEEDED = '2026-11-20T12:00:00Z'

const seed = (kind: FicheKind, name: string, heist?: [number, number, string[]]): FicheView => ({
  id: `fiche-${name.toLowerCase().replaceAll(/\W+/gu, '-')}`,
  kind,
  name,
  price: heist?.[0] ?? null,
  durationSeconds: heist?.[1] ?? null,
  material: heist?.[2] ?? [],
  gives: null,
  url: null,
  notes: null,
  source: SOURCE,
  checkedOn: '2026-11-20',
  updatedBy: null,
  updatedAt: SEEDED,
})

const FICHES: FicheView[] = [
  seed('braquage', 'Looty Bay Bank', [424_000, 378, ['ID Card', 'Drill', 'Mini Drill']]),
  seed('braquage', 'Police Station', [74_320, 182, ['Keycard', 'ID Card', 'Mini Drill']]),
  seed('braquage', 'Strip Club', [32_840, 131, ['Room Key', 'Safe Key', 'Mini Drill']]),
  seed('braquage', 'Grand Hotel', [30_956, 123, ['Keycard', 'Mini Drill', 'Jammer']]),
  seed('braquage', 'Cottage No. 3', [21_904, 134, ['Mini Drill']]),
  seed('braquage', 'Gas Station', [13_300, 195, ['Room Key', 'Safe Key', 'Mini Drill']]),
  seed('braquage', 'Cottage No. 5', [8504, 74, ['Mini Drill']]),
  seed('braquage', 'Art Gallery', [5300, 120, ['Keycard', 'Mini Drill', 'Glass Cutter']]),
  ...['ID Card', 'Keycard', 'Room Key', 'Safe Key'].map((name) => seed('cle', name)),
  ...['Drill', 'Mini Drill', 'Jammer', 'Glass Cutter'].map((name) => seed('objet', name)),
]

let bareme: BaremeView = {
  stolenPercent: [100, 110, 120, 135, 150],
  cargoPercent: [100, 105, 110, 115, 125],
  launderingPerHour: 162_000,
  decoders: [1, 3, 5],
  fuses: [1, 3, 5],
  decoderSeconds: 12,
  jailYearCost: 500_000,
  jailYearsMax: 40,
  checkedOn: '2026-12-04',
  updatedBy: null,
  updatedAt: SEEDED,
}

const today = () => new Date(NOW).toISOString().slice(0, 10)

export const registerEncyclopedieRoutes = ({ route, requireGuild, fail }: EncyclopedieDeps) => {
  const G = '/api/guilds/:g'
  const find = (id: string) => {
    const index = FICHES.findIndex((f) => f.id === decodeURIComponent(id))
    if (index === -1) throw fail(404, "Cette fiche n'existe pas (ou plus) sur ce serveur.")
    return index
  }
  const write = (input: FicheInput, id: string, current?: FicheView): FicheView => {
    if (!input.name.trim()) throw fail(422, 'Indique le nom (60 caractères au plus).')
    if (input.kind === 'carte' && !input.url) throw fail(422, 'Une carte a besoin de son lien (https://…).')
    const clash = FICHES.some(
      (f) => f.id !== current?.id && f.kind === input.kind && f.name.toLowerCase() === input.name.trim().toLowerCase(),
    )
    if (clash) throw fail(409, 'Une fiche de cette sorte porte déjà ce nom : corrige-la plutôt.')
    return {
      id,
      kind: input.kind,
      name: input.name.trim(),
      price: input.price ?? null,
      durationSeconds: input.durationSeconds ?? null,
      material: input.material,
      gives: input.gives ?? null,
      url: input.url ?? null,
      notes: input.notes ?? null,
      source: input.source ?? null,
      checkedOn: today(),
      updatedBy: ME,
      updatedAt: new Date(NOW).toISOString(),
    }
  }
  route('GET', `${G}/encyclopedie`, (m): EncyclopediePage => {
    const guild = requireGuild(m[1] ?? '', 'encyclopedie.consulter')
    return {
      fiches: FICHES.toSorted((a, b) => a.kind.localeCompare(b.kind) || a.name.localeCompare(b.name)),
      bareme,
      canEdit: guild.perms.includes('encyclopedie.modifier'),
      canLaunchOp: guild.perms.includes('op.creer'),
    }
  })
  route('POST', `${G}/encyclopedie/fiches`, (m, _p, body): FicheView => {
    requireGuild(m[1] ?? '', 'encyclopedie.modifier')
    const fiche = write(body as FicheInput, nextId())
    FICHES.push(fiche)
    return fiche
  })
  route('PUT', `${G}/encyclopedie/fiches/:id`, (m, _p, body): FicheView => {
    requireGuild(m[1] ?? '', 'encyclopedie.modifier')
    const index = find(m[2] ?? '')
    const fiche = write(body as FicheInput, FICHES[index]?.id ?? '', FICHES[index])
    FICHES[index] = fiche
    return fiche
  })
  route('DELETE', `${G}/encyclopedie/fiches/:id`, (m) => {
    requireGuild(m[1] ?? '', 'encyclopedie.modifier')
    FICHES.splice(find(m[2] ?? ''), 1)
    return null
  })
  route('PUT', `${G}/encyclopedie/bareme`, (m, _p, body): BaremeView => {
    requireGuild(m[1] ?? '', 'encyclopedie.modifier')
    bareme = {
      ...bareme,
      ...(body as BaremeInput),
      checkedOn: today(),
      updatedBy: ME,
      updatedAt: new Date(NOW).toISOString(),
    }
    return bareme
  })
}
