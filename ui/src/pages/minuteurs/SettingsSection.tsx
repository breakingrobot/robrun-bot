// Durées de référence du serveur (`minuteur.regler`) : une valeur par ligne, enregistrée et journalisée à part.

import { useState } from 'react'

import { useSaveTimerSetting } from '@/api/queries-minuteurs'
import type { TimerSettingView } from '@/api/types'
import { Button } from '@/atoms/Button'
import { Input } from '@/atoms/Input'
import { settingValueLabel } from '@/lib/minuteurs'
import { Section } from '@/molecules/Section'

export type SettingsSectionProps = { guildId: string; settings: TimerSettingView[] }

const SettingRow = ({ guildId, setting }: { guildId: string; setting: TimerSettingView }) => {
  const [value, setValue] = useState(String(setting.value))
  const mutation = useSaveTimerSetting(guildId)
  const number = /^\d+$/u.test(value.trim()) ? Number(value) : Number.NaN
  const valid = number >= setting.min && number <= setting.max
  const unit = setting.unit === 'percent' ? '%' : 'min'
  return (
    <li className="grid gap-2 rounded-xl border bg-card px-4 py-3 shadow-xs sm:grid-cols-[1fr_auto] sm:items-center">
      <div className="min-w-0">
        <p className="font-medium text-ink">{setting.label}</p>
        <p className="text-xs text-ink-subtle">
          Par défaut : {settingValueLabel(setting.unit, setting.defaultValue)} · de {setting.min} à {setting.max} {unit}
        </p>
      </div>
      <form
        className="flex items-center gap-2"
        onSubmit={(event) => {
          event.preventDefault()
          if (valid) mutation.mutate({ key: setting.key, value: number })
        }}
      >
        <Input
          aria-label={setting.label}
          aria-invalid={!valid}
          inputMode="numeric"
          className="w-24"
          value={value}
          onChange={(event) => setValue(event.target.value)}
        />
        <span className="text-sm text-ink-muted">{unit}</span>
        <Button size="sm" type="submit" disabled={!valid || number === setting.value || mutation.isPending}>
          Enregistrer
        </Button>
      </form>
    </li>
  )
}

export const SettingsSection = ({ guildId, settings }: SettingsSectionProps) => (
  <Section
    id="reglages"
    title="Durées de référence"
    description="Réglages du serveur, à corriger quand le jeu change : les prochains minuteurs en tiennent compte. Chaque changement va au journal du staff."
  >
    <ul className="grid gap-2">
      {settings.map((setting) => (
        <SettingRow key={`${setting.key}-${setting.value}`} guildId={guildId} setting={setting} />
      ))}
    </ul>
  </Section>
)
