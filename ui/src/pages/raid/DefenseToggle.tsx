// Rôle Défense de la personne connectée : prévenue des alertes quand elle est en jeu.

import { useId } from 'react'

import { useSetRaidDefense } from '@/api/queries-raid'
import { Label } from '@/atoms/Label'
import { Switch } from '@/atoms/Switch'

export type DefenseToggleProps = { guildId: string; active: boolean }

export const DefenseToggle = ({ guildId, active }: DefenseToggleProps) => {
  const id = useId()
  const mutation = useSetRaidDefense(guildId)
  return (
    <div className="flex items-center gap-2">
      <Switch
        id={id}
        checked={active}
        disabled={mutation.isPending}
        onCheckedChange={(checked) => mutation.mutate(checked)}
      />
      <Label htmlFor={id}>Rôle Défense</Label>
    </div>
  )
}
