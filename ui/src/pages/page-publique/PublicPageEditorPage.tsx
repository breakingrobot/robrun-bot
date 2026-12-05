import { useQuery } from '@tanstack/react-query'
import { ExternalLink } from 'lucide-react'

import { publicPageSettingsQuery } from '@/api/queries-page-publique'
import { Button } from '@/atoms/Button'
import { hasPerm } from '@/lib/guild'
import { useGuild } from '@/lib/guild-context'
import { Forbidden } from '@/molecules/Forbidden'
import { PageHeader } from '@/molecules/PageHeader'
import { PageSkeleton } from '@/molecules/PageSkeleton'
import { QueryError } from '@/molecules/QueryError'
import { PublicPageForm } from '@/pages/page-publique/PublicPageForm'

export const PublicPageEditorPage = () => {
  const { guild } = useGuild()
  const allowed = hasPerm(guild, 'site.page_publique')
  const query = useQuery({ ...publicPageSettingsQuery(guild.id), enabled: allowed })
  if (!allowed) return <Forbidden>La page publique se règle par les admins du serveur.</Forbidden>
  return (
    <>
      <PageHeader
        title="Page publique"
        description={`${guild.name} · vitrine du clan lisible sans connexion, avec le bouton « Postuler »`}
        actions={
          query.data?.enabled ? (
            <Button asChild variant="outline" size="sm">
              <a href={query.data.publicPath} target="_blank" rel="noopener noreferrer">
                Voir la page <ExternalLink aria-hidden />
              </a>
            </Button>
          ) : undefined
        }
      />
      {query.isPending ? (
        <PageSkeleton stats={0} rows={3} />
      ) : query.isError ? (
        <QueryError error={query.error} retry={() => void query.refetch()} />
      ) : (
        // Clé : un enregistrement repart des réglages renvoyés par le bot.
        <PublicPageForm
          key={query.data.updatedAt ?? 'jamais'}
          guildId={guild.id}
          settings={query.data}
          canSave={guild.inGroup}
        />
      )}
    </>
  )
}
