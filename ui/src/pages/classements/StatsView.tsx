import { useState } from 'react'

import type { StatsCategory, StatsResponse } from '@/api/types'
import { ToggleGroup, ToggleGroupItem } from '@/atoms/ToggleGroup'
import { CATEGORY_HINTS, CATEGORY_SHORT, myLine } from '@/lib/stats'
import { Section } from '@/molecules/Section'
import { AwardsList } from '@/pages/classements/AwardsList'
import { CATEGORY_ICONS } from '@/pages/classements/category-icons'
import { CollectiveResults } from '@/pages/classements/CollectiveResults'
import { JailForm } from '@/pages/classements/JailForm'
import { Leaderboard } from '@/pages/classements/Leaderboard'

export type StatsViewProps = {
  guildId: string
  data: StatsResponse
  userId: string
  /** Lien vers les fiches (`membre.fiche`). */
  sheets: string | undefined
}

export const StatsView = ({ guildId, data, userId, sheets }: StatsViewProps) => {
  const [category, setCategory] = useState<StatsCategory>('temps_de_jeu')
  const board = data.boards.find((item) => item.category === category) ?? data.boards[0]
  const mine = board ? myLine(board, userId) : undefined
  const hint =
    category === 'reactivite'
      ? `${CATEGORY_HINTS.reactivite} À partir de ${data.minDefensesForSpeed} défenses.`
      : CATEGORY_HINTS[category]
  return (
    <>
      <Section id="resultats" title="Résultats du clan" description={data.label}>
        <CollectiveResults results={data.collective} />
      </Section>
      {data.cycleId !== null && (
        <Section
          id="distinctions"
          title="Distinctions"
          description={
            data.awardsFinal
              ? 'Recalculées avec le clan et les déclarations d’aujourd’hui : le bilan du wipe garde celles du moment.'
              : 'Provisoires : elles seront publiées avec le bilan du wipe.'
          }
        >
          <AwardsList awards={data.awards} sheets={sheets} />
        </Section>
      )}
      <Section
        id="classements"
        title="Classements"
        description={mine ? `${hint} Votre place : ${mine.rank} (${mine.display}).` : hint}
      >
        <ToggleGroup
          type="single"
          value={category}
          onValueChange={(value) => value && setCategory(value as StatsCategory)}
          aria-label="Catégorie"
          className="mb-3"
        >
          {data.boards.map((item) => {
            const Icon = CATEGORY_ICONS[item.category]
            return (
              <ToggleGroupItem key={item.category} value={item.category}>
                <Icon aria-hidden />
                <span className="sm:hidden">{CATEGORY_SHORT[item.category]}</span>
                <span className="hidden sm:inline">{item.label}</span>
              </ToggleGroupItem>
            )
          })}
        </ToggleGroup>
        {board && <Leaderboard board={board} userId={userId} sheets={sheets} />}
      </Section>
      {data.jail && (data.canDeclare || data.canManage) && (
        <Section id="prison" title="Années de prison" description="Déclarées au wipe : elles comptent au classement.">
          <JailForm
            key={data.jail.cycleId}
            guildId={guildId}
            jail={data.jail}
            canDeclare={data.canDeclare}
            canManage={data.canManage}
            clanMembers={data.clanMembers}
          />
        </Section>
      )}
    </>
  )
}
