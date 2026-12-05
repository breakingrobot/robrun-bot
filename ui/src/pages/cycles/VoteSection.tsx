// Vote du prochain serveur de jeu : une voix par membre, la proposition la plus votée d'abord.

import { Plus, ThumbsUp } from 'lucide-react'
import { useState } from 'react'
import type { FormEvent } from 'react'

import { usePropose, useVote } from '@/api/queries-clan'
import type { Vote } from '@/api/types'
import { Button } from '@/atoms/Button'
import { Card } from '@/atoms/Card'
import { Input } from '@/atoms/Input'
import { cycleTitle } from '@/lib/clan'
import { plural } from '@/lib/format'
import { useGuild } from '@/lib/guild-context'
import { EmptyState } from '@/molecules/EmptyState'
import { Section } from '@/molecules/Section'

export type VoteSectionProps = { vote: Vote; canVote: boolean }

export const VoteSection = ({ vote, canVote }: VoteSectionProps) => {
  const { guild } = useGuild()
  const [server, setServer] = useState('')
  const propose = usePropose(guild.id)
  const cast = useVote(guild.id)
  const total = vote.proposals.reduce((sum, item) => sum + item.votes, 0)

  const submit = (event: FormEvent) => {
    event.preventDefault()
    if (!server.trim()) return
    propose.mutate({ serverId: server.trim() }, { onSuccess: () => setServer('') })
  }

  return (
    <Section title="Prochain serveur" description="Le vote repart de zéro quand le dernier cycle ouvert est clos.">
      <Card className="gap-0 py-0">
        {vote.proposals.length === 0 ? (
          <EmptyState title="Aucune proposition" className="border-0 shadow-none" />
        ) : (
          <ul className="divide-y">
            {vote.proposals.map((proposal) => {
              const share = total === 0 ? 0 : Math.round((proposal.votes / total) * 100)
              return (
                <li key={proposal.id} className="flex items-center gap-3 px-4 py-2.5">
                  <div className="min-w-0 flex-1">
                    <p className="truncate text-sm font-medium text-ink">{cycleTitle(proposal)}</p>
                    <div className="mt-1 h-1.5 overflow-hidden rounded-full bg-surface-sunken" aria-hidden>
                      <div className="h-full rounded-full bg-brand" style={{ width: `${share}%` }} />
                    </div>
                  </div>
                  <span className="text-sm text-ink-muted tabular-nums">{plural(proposal.votes, 'voix', 'voix')}</span>
                  {canVote && (
                    <Button
                      size="sm"
                      variant={proposal.mine ? 'default' : 'outline'}
                      aria-pressed={proposal.mine}
                      disabled={cast.isPending || proposal.mine}
                      onClick={() => cast.mutate(proposal.id)}
                    >
                      <ThumbsUp aria-hidden /> {proposal.mine ? 'Votre choix' : 'Voter'}
                    </Button>
                  )}
                </li>
              )
            })}
          </ul>
        )}
        {canVote && (
          <form className="flex gap-2 border-t px-4 py-3" onSubmit={submit}>
            <Input
              aria-label="Serveur de jeu à proposer"
              placeholder="EU-0 1810"
              value={server}
              onChange={(event) => setServer(event.target.value)}
            />
            <Button type="submit" variant="outline" disabled={propose.isPending || !server.trim()}>
              <Plus aria-hidden /> Proposer
            </Button>
          </form>
        )}
      </Card>
    </Section>
  )
}
