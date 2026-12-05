// Section « Accueil » de la page Configuration : chargement des réglages, puis le formulaire.

import { useQuery } from '@tanstack/react-query'

import { welcomeSettingsQuery } from '@/api/queries-reglages-accueil'
import { Skeleton } from '@/atoms/Skeleton'
import { useGuild } from '@/lib/guild-context'
import { QueryError } from '@/molecules/QueryError'
import { Section } from '@/molecules/Section'
import { WelcomeSettingsForm } from '@/pages/configuration/WelcomeSettingsForm'

export const WelcomeSettings = () => {
  const { guild, me } = useGuild()
  const query = useQuery(welcomeSettingsQuery(guild.id))
  return (
    <Section
      id="accueil"
      title="Accueil"
      description="Message de bienvenue à chaque arrivée sur le serveur, message de départ à chaque départ. Aussi : /config accueil."
    >
      {query.isPending ? (
        <Skeleton className="h-72 rounded-xl" />
      ) : query.isError ? (
        <QueryError error={query.error} retry={() => void query.refetch()} />
      ) : (
        // Clé : un enregistrement, ici ou sur Discord, repart des réglages renvoyés par le bot.
        <WelcomeSettingsForm
          key={query.data.updatedAt ?? 'jamais'}
          guildId={guild.id}
          settings={query.data}
          viewer={{ name: me.user?.name ?? 'Nouveau membre', avatarUrl: me.user?.avatarUrl ?? null }}
        />
      )}
    </Section>
  )
}
