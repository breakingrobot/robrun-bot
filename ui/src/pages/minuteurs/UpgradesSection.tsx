// Améliorations mémorisées : culture (ventilateur, pompe à eau, lampe UV), réacteur du labo, outils d'ouverture.

import { useId, useState } from 'react'

import { useSaveTimerUpgrades } from '@/api/queries-minuteurs'
import type { TimerUpgrades } from '@/api/types'
import { Button } from '@/atoms/Button'
import { Checkbox } from '@/atoms/Checkbox'
import { Label } from '@/atoms/Label'
import { ToggleGroup, ToggleGroupItem } from '@/atoms/ToggleGroup'
import { Section } from '@/molecules/Section'

export type UpgradesSectionProps = { guildId: string; upgrades: TimerUpgrades; canAct: boolean }

const CULTURE: { key: 'fan' | 'pump' | 'uvLamp'; label: string }[] = [
  { key: 'fan', label: 'Ventilateur' },
  { key: 'pump', label: 'Pompe à eau' },
  { key: 'uvLamp', label: 'Lampe UV' },
]

export const UpgradesSection = ({ guildId, upgrades, canAct }: UpgradesSectionProps) => {
  const [draft, setDraft] = useState(upgrades)
  const mutation = useSaveTimerUpgrades(guildId)
  const id = useId()
  const changed = JSON.stringify(draft) !== JSON.stringify(upgrades)
  return (
    <Section
      id="ameliorations"
      title="Mes améliorations"
      description="Les durées des prochains minuteurs en tiennent compte ; ceux en cours gardent leur échéance."
      actions={
        canAct ? (
          <Button size="sm" disabled={!changed || mutation.isPending} onClick={() => mutation.mutate(draft)}>
            Enregistrer
          </Button>
        ) : undefined
      }
    >
      <div className="grid gap-5 sm:grid-cols-3">
        <fieldset className="grid gap-2">
          <legend className="mb-1 text-sm font-medium text-ink-muted">Culture</legend>
          {CULTURE.map(({ key, label }) => (
            <div key={key} className="flex items-center gap-2">
              <Checkbox
                id={`${id}-${key}`}
                checked={draft[key]}
                disabled={!canAct}
                onCheckedChange={(checked) => setDraft((current) => ({ ...current, [key]: checked === true }))}
              />
              <Label htmlFor={`${id}-${key}`}>{label}</Label>
            </div>
          ))}
        </fieldset>
        <div className="grid content-start gap-2">
          <span className="text-sm font-medium text-ink-muted">Réacteur du labo</span>
          <ToggleGroup
            type="single"
            aria-label="Réacteur du labo"
            value={String(draft.reactor)}
            disabled={!canAct}
            onValueChange={(value) => value && setDraft((current) => ({ ...current, reactor: Number(value) }))}
          >
            {['I', 'II', 'III'].map((label, index) => (
              <ToggleGroupItem key={label} value={String(index + 1)}>
                {label}
              </ToggleGroupItem>
            ))}
          </ToggleGroup>
        </div>
        <div className="grid content-start gap-2">
          <span className="text-sm font-medium text-ink-muted">Outils d’ouverture</span>
          <ToggleGroup
            type="single"
            aria-label="Outils d’ouverture"
            value={String(draft.tools)}
            disabled={!canAct}
            onValueChange={(value) => value && setDraft((current) => ({ ...current, tools: Number(value) }))}
          >
            {[0, 1, 2, 3].map((tools) => (
              <ToggleGroupItem key={tools} value={String(tools)}>
                {tools}
              </ToggleGroupItem>
            ))}
          </ToggleGroup>
        </div>
      </div>
    </Section>
  )
}
