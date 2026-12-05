// Acceptations du règlement : rôle posé par « J'accepte », nombre et dernières personnes.

import type { InfoPanels } from '@/api/types'
import { formatDateTime, plural } from '@/lib/format'
import { EmptyState } from '@/molecules/EmptyState'
import { MemberName } from '@/molecules/MemberName'
import { RoleDot } from '@/molecules/RoleDot'
import { Section } from '@/molecules/Section'

export type AcceptancesSectionProps = { guildId: string; data: InfoPanels }

export const AcceptancesSection = ({ guildId, data }: AcceptancesSectionProps) => {
  const { acceptRole, acceptances } = data
  return (
    <Section
      title="Acceptations du règlement"
      description={
        acceptRole ? (
          <span className="inline-flex items-center gap-1.5">
            « J’accepte » pose le rôle <RoleDot color={acceptRole.color} /> {acceptRole.name} et note la date.
          </span>
        ) : (
          'Aucun rôle d’acceptation (/config infos role_acceptation:@…) : seule la date est notée.'
        )
      }
      id="acceptations"
    >
      {acceptances.total === 0 ? (
        <EmptyState title="Personne n’a encore accepté le règlement." />
      ) : (
        <>
          <p className="mb-2 text-sm text-ink-muted">
            {acceptances.total} {plural(acceptances.total, 'acceptation')}, les plus récentes d’abord. Ouvert à toute
            personne du serveur, membre du clan ou non ; effacé à son départ.
          </p>
          <ul className="grid gap-2">
            {acceptances.recent.map((acceptance) => (
              <li key={acceptance.member.id} className="flex flex-wrap items-center justify-between gap-x-4 gap-y-1">
                <MemberName member={acceptance.member} guildId={guildId} linked={false} />
                <span className="text-sm text-ink-subtle">{formatDateTime(acceptance.acceptedAt)}</span>
              </li>
            ))}
          </ul>
        </>
      )}
    </Section>
  )
}
