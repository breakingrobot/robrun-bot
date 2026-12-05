import { useQuery } from '@tanstack/react-query'

import { infoPanelsQuery } from '@/api/queries-infos'
import { hasPerm } from '@/lib/guild'
import { useGuild } from '@/lib/guild-context'
import { Forbidden } from '@/molecules/Forbidden'
import { PageHeader } from '@/molecules/PageHeader'
import { PageSkeleton } from '@/molecules/PageSkeleton'
import { QueryError } from '@/molecules/QueryError'
import { AcceptancesSection } from '@/pages/infos/AcceptancesSection'
import { InfoPanelForm } from '@/pages/infos/InfoPanelForm'

export const InfoPanelsPage = () => {
  const { guild } = useGuild()
  const allowed = hasPerm(guild, 'infos.regler')
  const query = useQuery({ ...infoPanelsQuery(guild.id), enabled: allowed })
  if (!allowed) return <Forbidden>Les panneaux d’information sont réservés aux admins du serveur.</Forbidden>
  return (
    <>
      <PageHeader
        title="Panneaux d’information"
        description={`${guild.name} · règlement, aide et recrutement, tenus à jour par le bot sur Discord`}
      />
      {query.isPending ? (
        <PageSkeleton stats={0} rows={3} />
      ) : query.isError ? (
        <QueryError error={query.error} retry={() => void query.refetch()} />
      ) : (
        <>
          {!query.data.ticketsEnabled && (
            <p className="mb-6 text-sm text-ink-muted" role="note">
              Le module ticket n’est pas configuré : les panneaux invitent à écrire au bot, mais aucun ticket ne
              s’ouvre.
            </p>
          )}
          {query.data.panels.map((panel) => (
            // Clé : un enregistrement repart des textes renvoyés par le bot.
            <InfoPanelForm
              key={`${panel.kind}-${panel.updatedAt ?? 'jamais'}`}
              guildId={guild.id}
              panel={panel}
              canSave={guild.inGroup}
            />
          ))}
          <AcceptancesSection guildId={guild.id} data={query.data} />
        </>
      )}
    </>
  )
}
