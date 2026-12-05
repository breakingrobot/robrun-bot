import { CalendarClock } from 'lucide-react'

import type { OpsBoard } from '@/api/types'
import { useNow } from '@/hooks/use-now'
import { EmptyState } from '@/molecules/EmptyState'
import { Section } from '@/molecules/Section'
import { AbsencesSection } from '@/pages/ops/AbsencesSection'
import { AttendanceSection } from '@/pages/ops/AttendanceSection'
import { OpCard } from '@/pages/ops/OpCard'
import { PastOps } from '@/pages/ops/PastOps'

export type OpsViewProps = {
  guildId: string
  board: OpsBoard
  /** Membre du clan avec `op.repondre` : répondre, déclarer ses absences. */
  canAnswer: boolean
  /** Lien vers les fiches (`membre.fiche`). */
  sheets: string | undefined
}

export const OpsView = ({ guildId, board, canAnswer, sheets }: OpsViewProps) => {
  const now = useNow()
  return (
    <>
      <Section id="a-venir" title="À venir" description="Répondez Présent, Retard ou Absent sur chaque op.">
        {board.upcoming.length === 0 ? (
          <EmptyState title="Aucune op prévue" icon={<CalendarClock aria-hidden />}>
            {board.canCreate ? 'Créez la prochaine avec « Nouvelle op ».' : 'Les lieutenants les annoncent ici.'}
          </EmptyState>
        ) : (
          <div className="grid gap-4">
            {board.upcoming.map((op) => (
              <OpCard
                key={op.id}
                guildId={guildId}
                op={op}
                canAnswer={canAnswer}
                canManage={board.canCreate}
                now={now}
              />
            ))}
          </div>
        )}
      </Section>
      {canAnswer && <AbsencesSection guildId={guildId} />}
      {board.canSeeAttendance && <AttendanceSection guildId={guildId} sheets={sheets} />}
      <PastOps ops={board.past} />
    </>
  )
}
