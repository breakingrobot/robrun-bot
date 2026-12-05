import { useGuild } from '@/lib/guild-context'
import { Forbidden } from '@/molecules/Forbidden'
import { PageHeader } from '@/molecules/PageHeader'
import { ModulesStatus } from '@/pages/configuration/ModulesStatus'

export const ConfigurationPage = () => {
  const { guild } = useGuild()
  if (!guild.isAdmin) return <Forbidden>Réservé aux personnes qui peuvent « Gérer le serveur ».</Forbidden>
  return (
    <>
      <PageHeader title="Configuration" description={`${guild.name} · état des modules`} />
      <ModulesStatus />
    </>
  )
}
