// Membres sanctionnés : avertissements actifs, notes, levées ; un clic ouvre l'historique du membre.

import { Link } from '@tanstack/react-router'

import type { SanctionMemberView } from '@/api/types'
import { Badge } from '@/atoms/Badge'
import { formatDate } from '@/lib/format'
import { tallyText } from '@/lib/sanctions'
import { MemberAvatar } from '@/molecules/MemberAvatar'
import { Section } from '@/molecules/Section'

export type MembersTallyProps = { guildId: string; members: SanctionMemberView[] }

export const MembersTally = ({ guildId, members }: MembersTallyProps) =>
  members.length === 0 ? null : (
    <Section
      id="membres"
      title="Membres sanctionnés"
      description="Le bot compte, le staff décide : aucune exclusion automatique."
    >
      <ul className="grid gap-2 sm:grid-cols-2">
        {members.map((row) => (
          <li key={row.member.id}>
            <Link
              to="/serveurs/$guildId/sanctions"
              params={{ guildId }}
              search={{ membre: row.member.id }}
              className="tap flex items-center gap-3 rounded-xl border bg-card px-4 py-2.5 text-sm shadow-xs hover:border-brand"
            >
              <MemberAvatar member={row.member} className="size-7" />
              <span className="grid min-w-0 gap-0.5">
                <span className="truncate font-medium text-ink">{row.member.name}</span>
                <span className="text-xs text-ink-muted">
                  {tallyText(row)} · dernière le {formatDate(row.lastAt)}
                </span>
              </span>
              {row.activeWarnings > 0 && (
                <Badge variant="danger" className="ml-auto">
                  {row.activeWarnings}
                </Badge>
              )}
            </Link>
          </li>
        ))}
      </ul>
    </Section>
  )
