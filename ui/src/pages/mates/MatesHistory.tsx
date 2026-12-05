import type { MatesSearchView } from '@/api/types'
import { Badge } from '@/atoms/Badge'
import { formatDateTime } from '@/lib/format'
import { searchState } from '@/lib/mates'
import { Section } from '@/molecules/Section'

export type MatesHistoryProps = { searches: MatesSearchView[] }

/** Dernières recherches closes : activité, groupe, issue. */
export const MatesHistory = ({ searches }: MatesHistoryProps) =>
  searches.length === 0 ? null : (
    <Section id="historique" title="Historique" description="Les vingt dernières recherches closes.">
      <ul className="grid gap-2">
        {searches.map((search) => {
          const state = searchState(search, 0)
          return (
            <li
              key={search.id}
              className="flex flex-wrap items-center gap-x-3 gap-y-1 rounded-xl border bg-card px-4 py-2.5 text-sm shadow-xs"
            >
              <span className="font-medium text-ink">{search.title}</span>
              <span className="text-ink-muted">{formatDateTime(search.createdAt)}</span>
              <Badge variant={search.filledAt ? 'brand' : 'outline'}>
                {search.members.length}/{search.size}
              </Badge>
              <span className="text-ink-muted">par {search.host.name}</span>
              {state.kind === 'closed' && <span className="text-ink-subtle">{state.reason}</span>}
            </li>
          )
        })}
      </ul>
    </Section>
  )
