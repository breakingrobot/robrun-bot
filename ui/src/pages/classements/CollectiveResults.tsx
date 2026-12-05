// Résultats du clan sur la période : ops réussies ou échouées, issues des alertes raid.

import type { StatsCollective } from '@/api/types'
import { successRate } from '@/lib/stats'
import { StatCard } from '@/molecules/StatCard'
import { StatGrid } from '@/molecules/StatGrid'

export const CollectiveResults = ({ results }: { results: StatsCollective }) => {
  const rate = successRate(results.opsWon, results.opsLost)
  return (
    <StatGrid>
      <StatCard
        label="Ops réussies"
        value={`${results.opsWon} / ${results.opsWon + results.opsLost}`}
        hint={rate === null ? 'Aucune op close' : `${rate} % de réussite`}
        tone="staff"
      />
      <StatCard label="Raids repoussés" value={results.alertsRepelled} tone="staff" />
      <StatCard
        label="Bases raidées"
        value={results.alertsRaided}
        tone={results.alertsRaided > 0 ? 'danger' : 'default'}
      />
      <StatCard label="Fausses alertes" value={results.falseAlarms} tone="muted" />
    </StatGrid>
  )
}
