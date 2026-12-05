import { getRouteApi, useNavigate } from '@tanstack/react-router'
import { Search } from 'lucide-react'

import type { Members } from '@/api/types'
import { Checkbox } from '@/atoms/Checkbox'
import { Input } from '@/atoms/Input'
import { Label } from '@/atoms/Label'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/atoms/Select'
import { plural } from '@/lib/format'
import { hasPerm } from '@/lib/guild'
import { useGuild } from '@/lib/guild-context'
import { filterMembers, INACTIVITY_CHOICES } from '@/lib/members'
import { ALL, compact } from '@/lib/search'
import { EmptyState } from '@/molecules/EmptyState'
import { Field } from '@/molecules/Field'
import type { MembersSearch } from '@/pages/members/members-search'
import { MembersTable } from '@/pages/members/MembersTable'

const route = getRouteApi('/serveurs/$guildId/membres/')

export type MembersViewProps = { data: Members }

export const MembersView = ({ data }: MembersViewProps) => {
  const { guild } = useGuild()
  const search = route.useSearch()
  const navigate = useNavigate({ from: '/serveurs/$guildId/membres/' })
  const rows = filterMembers(data.items, { q: search.q, inactifs: search.inactifs, nonLies: search.nonLies === 1 })
  const update = (next: { [K in keyof MembersSearch]?: MembersSearch[K] | undefined }) =>
    void navigate({ search: (current) => compact({ ...current, ...next }), replace: true })
  const linked = data.items.filter((row) => row.linked === true).length
  return (
    <div className="grid gap-4">
      <div className="flex flex-wrap items-end gap-3">
        <Field label="Rechercher" className="w-64 max-w-full">
          {(props) => (
            <div className="relative">
              <Search className="absolute top-1/2 left-2.5 size-4 -translate-y-1/2 text-ink-subtle" aria-hidden />
              <Input
                {...props}
                className="pl-8"
                placeholder="Nom Discord ou Steam"
                value={search.q ?? ''}
                onChange={(event) => update({ q: event.target.value || undefined })}
              />
            </div>
          )}
        </Field>
        <Field label="Activité" className="w-56 max-w-full">
          {(props) => (
            <Select
              value={search.inactifs === undefined ? ALL : String(search.inactifs)}
              onValueChange={(value) => update({ inactifs: value === ALL ? undefined : Number(value) })}
            >
              <SelectTrigger {...props}>
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <SelectItem value={ALL}>Tous les membres</SelectItem>
                {INACTIVITY_CHOICES.map((days) => (
                  <SelectItem key={days} value={String(days)}>
                    Sans jouer depuis {days} jours
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          )}
        </Field>
        {data.staff && (
          <div className="flex min-h-9 items-center gap-2">
            <Checkbox
              id="membres-non-lies"
              checked={search.nonLies === 1}
              onCheckedChange={(value) => update({ nonLies: value === true ? 1 : undefined })}
            />
            <Label htmlFor="membres-non-lies">Compte Steam non lié</Label>
          </div>
        )}
        <p className="ml-auto text-sm text-ink-muted">
          {plural(rows.length, 'membre', 'membres')}
          {data.staff && ` · ${linked} lié${linked > 1 ? 's' : ''} sur ${data.items.length}`}
        </p>
      </div>
      {rows.length === 0 ? (
        <EmptyState title="Aucun membre ne correspond">Élargissez la recherche ou le filtre d’activité.</EmptyState>
      ) : (
        <MembersTable rows={rows} sheets={hasPerm(guild, 'membre.fiche') ? guild.id : undefined} staff={data.staff} />
      )}
    </div>
  )
}
