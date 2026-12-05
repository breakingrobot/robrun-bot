import { DoorOpen, ExternalLink, Flag, Gamepad2, UserPlus, Volume2 } from 'lucide-react'

import { useCloseMatesSearch, useJoinMatesSearch, useLeaveMatesSearch } from '@/api/queries-mates'
import type { MatesSearchView } from '@/api/types'
import { Badge } from '@/atoms/Badge'
import { Button } from '@/atoms/Button'
import { formatRelative, plural } from '@/lib/format'
import { searchState } from '@/lib/mates'
import type { SearchState } from '@/lib/mates'
import { ConfirmAction } from '@/molecules/ConfirmAction'
import { MemberName } from '@/molecules/MemberName'

export type SearchCardProps = {
  guildId: string
  search: MatesSearchView
  /** Membre du clan : rejoindre, quitter, clore (un admin hors du clan regarde). */
  canAct: boolean
  /** Lien vers les fiches (`membre.fiche`). */
  sheets: string | undefined
  now: number
}

const stateText = (state: SearchState): string => {
  switch (state.kind) {
    case 'open': {
      const places = plural(state.left, 'place', 'places')
      return state.minutes > 0 ? `${places} · fin dans ${state.minutes} min` : `${places} · fin imminente`
    }
    case 'complete': {
      return 'Groupe complet : retrouvez-vous en jeu.'
    }
    case 'closed': {
      return state.reason
    }
  }
}

/** Une recherche en cours : activité, places, membres, actions. */
export const SearchCard = ({ guildId, search, canAct, sheets, now }: SearchCardProps) => {
  const join = useJoinMatesSearch(guildId)
  const leave = useLeaveMatesSearch(guildId)
  const close = useCloseMatesSearch(guildId)
  const state = searchState(search, now)
  const complete = state.kind === 'complete'
  return (
    <article
      className={`grid gap-3 rounded-xl border bg-card px-4 py-3 shadow-xs ${complete ? 'border-brand/40' : 'border-staff/40'}`}
      aria-label={search.title}
    >
      <header className="flex flex-wrap items-start gap-2">
        <Gamepad2 aria-hidden className={`mt-0.5 size-5 ${complete ? 'text-brand' : 'text-staff'}`} />
        <div className="min-w-0 flex-1">
          <h3 className="font-semibold text-ink">{search.title}</h3>
          {search.note && <p className="text-sm break-words text-ink-muted">{search.note}</p>}
        </div>
        <Badge variant={complete ? 'brand' : 'success'}>
          {search.members.length}/{search.size}
        </Badge>
      </header>

      <p className="text-sm text-ink-muted">
        Lancée par {search.host.name} {formatRelative(search.createdAt, now)} · {stateText(state)}
      </p>

      <ul className="flex flex-wrap gap-x-4 gap-y-1 text-sm" aria-label="Membres du groupe">
        {search.members.map((member) => (
          <li key={member.id}>
            <MemberName member={member} guildId={sheets} />
          </li>
        ))}
      </ul>

      <footer className="flex flex-wrap items-center gap-2">
        {canAct && search.canJoin && (
          <Button size="sm" disabled={join.isPending} onClick={() => join.mutate(search.id)}>
            <UserPlus aria-hidden /> Rejoindre
          </Button>
        )}
        {search.mine && <Badge variant="success">Vous en êtes</Badge>}
        {canAct && search.canLeave && (
          <Button size="sm" variant="outline" disabled={leave.isPending} onClick={() => leave.mutate(search.id)}>
            <DoorOpen aria-hidden /> Quitter
          </Button>
        )}
        {canAct && search.canClose && (
          <ConfirmAction
            trigger={
              <Button size="sm" variant="outline">
                <Flag aria-hidden /> Clore
              </Button>
            }
            title="Clore la recherche ?"
            description={`${search.title} quitte le tableau et son message perd ses boutons.`}
            confirm="Clore la recherche"
            pending={close.isPending}
            onConfirm={() => close.mutate(search.id)}
          />
        )}
        {search.voiceChannelId && (
          <span className="inline-flex items-center gap-1 text-xs text-ink-muted">
            <Volume2 aria-hidden className="size-3.5" /> Vocal de groupe ouvert
          </span>
        )}
        {search.messageUrl && (
          <a
            href={search.messageUrl}
            target="_blank"
            rel="noreferrer"
            className="tap ml-auto inline-flex items-center gap-1 text-xs text-brand hover:underline"
          >
            Message sur Discord <ExternalLink aria-hidden className="size-3" />
          </a>
        )}
      </footer>
    </article>
  )
}
