import type { OpView } from '@/api/types'
import { extraComing, trioRows } from '@/lib/guerre'
import { cn } from '@/lib/utils'
import { More, names, Panel } from '@/pages/guerre/Panel'

/** Membres listés au plus dans le panneau d'une op sans composition. */
const MAX_COMING = 18
/** Trios montrés au plus (trois rangées de trois sur grand écran). */
const MAX_TRIOS = 9
/** Noms de « Viennent aussi » au plus. */
const MAX_EXTRA = 10

export type TrioBoardProps = { op: OpView }

/** Présents par trio et places libres ; liste simple des présents pour une op hors cycle. */
export const TrioBoard = ({ op }: TrioBoardProps) => {
  const rows = trioRows(op)
  const extra = extraComing(op)
  if (rows.length === 0) {
    const coming = op.responses.filter((r) => r.status !== 'absent')
    return (
      <Panel title={`Présents · ${coming.length}`} label="Présents" className="lg:row-span-2">
        {coming.length === 0 ? (
          <p className="text-xl text-ink-muted">Personne n’a encore répondu Présent.</p>
        ) : (
          <ul className="grid gap-x-6 gap-y-1 text-2xl sm:grid-cols-2 xl:grid-cols-3">
            {coming.slice(0, MAX_COMING).map((r) => (
              <li key={r.member.id} className="truncate">
                {r.member.name}
                {r.status === 'retard' && <span className="text-internal"> · retard</span>}
              </li>
            ))}
          </ul>
        )}
        <More count={coming.length - MAX_COMING} />
      </Panel>
    )
  }
  const { neededTrios, completeTrios } = op.composition ?? { neededTrios: null, completeTrios: 0 }
  return (
    <Panel
      title={`Trios · ${completeTrios} complet${completeTrios > 1 ? 's' : ''}${neededTrios === null ? '' : ` sur ${neededTrios}`}`}
      label="Trios"
      className="lg:row-span-2"
    >
      <div className="grid auto-rows-min gap-3 sm:grid-cols-2 lg:min-h-0 lg:overflow-hidden xl:grid-cols-3">
        {rows.slice(0, MAX_TRIOS).map((row) => (
          <section
            key={row.teamId}
            aria-label={`Trio ${row.name}`}
            className={cn(
              'rounded-lg border p-3',
              row.missing === 0 ? 'border-staff/50 bg-staff-soft' : row.absent ? 'opacity-60' : '',
            )}
          >
            <h3 className="truncate text-xl font-semibold text-ink">{row.name}</h3>
            <ul className="mt-1 grid text-xl">
              {row.coming.map(({ member, late }) => (
                <li key={member.id} className="truncate">
                  <span>{member.name}</span>
                  {late && <span className="text-internal"> · retard</span>}
                </li>
              ))}
            </ul>
            {row.missing > 0 && (
              <p className="mt-1 text-lg font-semibold text-danger">
                {row.missing} place{row.missing > 1 ? 's' : ''} libre{row.missing > 1 ? 's' : ''}
              </p>
            )}
            {row.suggested.length > 0 && (
              <p className="truncate text-base text-ink-muted">
                Proposés : {row.suggested.map((m) => m.name).join(', ')}
              </p>
            )}
          </section>
        ))}
      </div>
      <More count={rows.length - MAX_TRIOS} />
      {extra.length > 0 && (
        <p className="text-lg text-ink">
          Viennent aussi, sans place dans un trio :{' '}
          {names(
            extra.map(({ member, late }) => ({ name: late ? `${member.name} (retard)` : member.name })),
            MAX_EXTRA,
          )}
        </p>
      )}
    </Panel>
  )
}
