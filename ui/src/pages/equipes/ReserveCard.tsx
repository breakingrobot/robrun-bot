import { Hand } from 'lucide-react'

import { Button } from '@/atoms/Button'
import { plural } from '@/lib/format'
import { Section } from '@/molecules/Section'
import { useBoard } from '@/pages/equipes/board-context'
import { DropZone } from '@/pages/equipes/DropZone'
import { MemberChip } from '@/pages/equipes/MemberChip'
import { MemberMenu } from '@/pages/equipes/MemberMenu'

/** Réserve du clan : membres prêts à compléter une équipe, le plus ancien d'abord. */
export const ReserveCard = () => {
  const { board, canJoin, act, pending } = useBoard()
  const spot = { kind: 'reserve' } as const
  const canEnter = canJoin && !board.me.inReserve && !board.me.titulaireOf
  return (
    <Section
      title="Réserve"
      description={`${plural(board.reserve.length, 'membre prêt', 'membres prêts')} à compléter une équipe, le plus ancien d’abord.`}
      actions={
        canEnter ? (
          <Button size="sm" variant="outline" disabled={pending} onClick={() => act({ kind: 'reserve-join' })}>
            <Hand aria-hidden /> M’inscrire à la réserve
          </Button>
        ) : undefined
      }
    >
      <DropZone spot={spot} label="Réserve du clan" className="-m-1 p-1">
        {board.reserve.length === 0 ? (
          <p className="rounded-xl border border-dashed px-4 py-6 text-center text-sm text-ink-muted">
            Personne dans la réserve.
          </p>
        ) : (
          <ul className="grid gap-1.5 sm:grid-cols-2 lg:grid-cols-3">
            {board.reserve.map((item) => (
              <MemberChip key={item.member.id} item={item} spot={spot} menu={<MemberMenu item={item} spot={spot} />} />
            ))}
          </ul>
        )}
      </DropZone>
    </Section>
  )
}
