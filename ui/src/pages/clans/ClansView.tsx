import { Flag } from 'lucide-react'
import { useState } from 'react'

import type { ClanBoard, ClanStatus } from '@/api/types'
import { Input } from '@/atoms/Input'
import { ToggleGroup, ToggleGroupItem } from '@/atoms/ToggleGroup'
import { filterClans, isStatus, STATUS_LABELS, STATUS_ORDER } from '@/lib/clans'
import { EmptyState } from '@/molecules/EmptyState'
import { Section } from '@/molecules/Section'
import { ClanCard } from '@/pages/clans/ClanCard'
import { ClanSheet } from '@/pages/clans/ClanSheet'

export type ClansViewProps = {
  guildId: string
  board: ClanBoard
  /** Membre du clan : seul un membre écrit en son nom. */
  canAct: boolean
}

export const ClansView = ({ guildId, board, canAct }: ClansViewProps) => {
  const [status, setStatus] = useState<ClanStatus | 'tous'>('tous')
  const [query, setQuery] = useState('')
  const [opened, setOpened] = useState<string | null>(null)
  const shown = filterClans(board.clans, status, query)
  return (
    <>
      <Section id="clans" title="Clans adverses" description="Statut, bilan des affrontements et notes du staff.">
        <div className="mb-4 flex flex-col gap-3 sm:flex-row sm:items-center">
          <ToggleGroup
            type="single"
            value={status}
            onValueChange={(value) => {
              if (value === 'tous' || isStatus(value)) setStatus(value)
            }}
            aria-label="Statut"
            className="flex-wrap"
          >
            <ToggleGroupItem value="tous">Tous</ToggleGroupItem>
            {STATUS_ORDER.map((value) => (
              <ToggleGroupItem key={value} value={value}>
                {STATUS_LABELS[value]}
              </ToggleGroupItem>
            ))}
          </ToggleGroup>
          <Input
            type="search"
            value={query}
            placeholder="Nom ou tag"
            aria-label="Rechercher un clan"
            className="sm:max-w-xs"
            onChange={(event) => setQuery(event.target.value)}
          />
        </div>
        {shown.length === 0 ? (
          <EmptyState title="Aucun clan" icon={<Flag aria-hidden />}>
            {board.clans.length === 0
              ? 'Aucun clan dans la liste : un Lieutenant en ajoute ici ou avec /clan ajouter sur Discord.'
              : 'Aucun clan ne correspond à ces filtres.'}
          </EmptyState>
        ) : (
          <ul className="grid gap-3 sm:grid-cols-2 xl:grid-cols-3">
            {shown.map((clan) => (
              <ClanCard key={clan.id} clan={clan} onOpen={setOpened} />
            ))}
          </ul>
        )}
      </Section>
      <ClanSheet guildId={guildId} clanId={opened} canAct={canAct} onClose={() => setOpened(null)} />
    </>
  )
}
