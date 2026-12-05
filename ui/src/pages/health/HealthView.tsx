import { useQuery } from '@tanstack/react-query'
import { AlertTriangle, CheckCircle2 } from 'lucide-react'

import { healthQuery } from '@/api/queries-site'
import { Badge } from '@/atoms/Badge'
import { Card } from '@/atoms/Card'
import { formatBytes, formatDateTime, formatDuration, formatNumber } from '@/lib/format'
import { useGuild } from '@/lib/guild-context'
import { EmptyState } from '@/molecules/EmptyState'
import { PageHeader } from '@/molecules/PageHeader'
import { PageSkeleton } from '@/molecules/PageSkeleton'
import { QueryError } from '@/molecules/QueryError'
import { Section } from '@/molecules/Section'
import { StatCard } from '@/molecules/StatCard'
import { StatGrid } from '@/molecules/StatGrid'

export const HealthView = () => {
  const { guild } = useGuild()
  const query = useQuery(healthQuery(guild.id))

  if (query.isPending) return <PageSkeleton stats={4} />
  if (query.isError) return <QueryError error={query.error} retry={() => void query.refetch()} />
  const health = query.data
  const connected = health.shards.filter((shard) => shard.connected)
  const latencies = connected.flatMap((shard) => (shard.latencyMs === null ? [] : [shard.latencyMs]))
  const latency = latencies.length > 0 ? Math.round(latencies.reduce((a, b) => a + b, 0) / latencies.length) : null

  return (
    <>
      <PageHeader title="Santé" description={`${guild.name} · état du bot et dernières erreurs`} />
      <StatGrid>
        <StatCard
          label="Gateway Discord"
          value={health.shards.length === 0 ? 'Démarrage' : `${connected.length} / ${health.shards.length}`}
          tone={health.shards.length > 0 && connected.length === health.shards.length ? 'staff' : 'danger'}
          hint={latency === null ? 'shard(s) connecté(s)' : `shard(s) connecté(s) · ${formatNumber(latency)} ms`}
        />
        <StatCard
          label="En ligne depuis"
          value={formatDuration(health.uptimeSeconds)}
          hint={`démarré le ${formatDateTime(health.startedAt)}`}
        />
        <StatCard
          label="Base de données"
          value={health.databaseBytes === null ? '—' : formatBytes(health.databaseBytes)}
        />
        <StatCard label="Version" value={health.version} hint={health.commit ? `commit ${health.commit}` : null} />
      </StatGrid>

      {!health.messageContent && (
        <p className="mt-6 flex items-start gap-2 rounded-md bg-danger-soft px-3 py-2 text-sm text-danger">
          <AlertTriangle className="mt-0.5 size-4 shrink-0" aria-hidden />
          Le Message Content Intent est désactivé : le bot ne lit pas les commandes du staff (« !r », « !close »…) dans
          les fils des tickets.
        </p>
      )}

      <Section
        title="Dernières erreurs"
        description={
          health.global
            ? 'Avertissements et erreurs du journal du bot, tous serveurs (100 au plus, depuis le démarrage).'
            : 'Avertissements et erreurs liés à ce serveur (depuis le démarrage). Les autres ne sont visibles que pour qui administre tous les serveurs du bot.'
        }
      >
        {health.errors.length === 0 ? (
          <EmptyState title="Aucune erreur récente" icon={<CheckCircle2 />} />
        ) : (
          <Card className="py-0">
            <ol className="divide-y">
              {health.errors.map((error) => (
                <li key={`${error.at}-${error.target}-${error.message}`} className="px-4 py-3">
                  <div className="flex flex-wrap items-center gap-2 text-xs">
                    <Badge variant={error.level === 'ERROR' ? 'danger' : 'warning'}>
                      {error.level === 'ERROR' ? 'Erreur' : 'Avertissement'}
                    </Badge>
                    <time dateTime={error.at} className="text-ink-muted tabular-nums">
                      {formatDateTime(error.at)}
                    </time>
                    <span className="truncate font-mono text-ink-subtle">{error.target}</span>
                  </div>
                  <p className="mt-1 text-sm break-words text-ink">{error.message}</p>
                </li>
              ))}
            </ol>
          </Card>
        )}
      </Section>
    </>
  )
}
