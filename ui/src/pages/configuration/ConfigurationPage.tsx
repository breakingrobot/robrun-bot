import { hasPerm } from '@/lib/guild'
import { useGuild } from '@/lib/guild-context'
import { Forbidden } from '@/molecules/Forbidden'
import { PageHeader } from '@/molecules/PageHeader'
import { ModulesStatus } from '@/pages/configuration/ModulesStatus'
import { WelcomeSettings } from '@/pages/configuration/WelcomeSettings'

export const ConfigurationPage = () => {
  const { guild } = useGuild()
  const welcome = hasPerm(guild, 'accueil.regler')
  if (!guild.isAdmin && !welcome) {
    return <Forbidden>Réservé aux personnes qui peuvent « Gérer le serveur ».</Forbidden>
  }
  return (
    <>
      <PageHeader
        title="Configuration"
        description={guild.isAdmin ? `${guild.name} · état des modules` : `${guild.name} · accueil`}
      />
      {guild.isAdmin && <ModulesStatus />}
      {welcome && <WelcomeSettings />}
    </>
  )
}
