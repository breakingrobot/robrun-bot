// Statut d'un clan, modifiable par les Leads (`clan.statut`) : un clic l'enregistre.

import { useSetClanStatus } from '@/api/queries-clans'
import type { ClanStatus } from '@/api/types'
import { ToggleGroup, ToggleGroupItem } from '@/atoms/ToggleGroup'
import { isStatus, STATUS_LABELS, STATUS_ORDER } from '@/lib/clans'

export type StatusPickerProps = { guildId: string; clanId: string; status: ClanStatus }

export const StatusPicker = ({ guildId, clanId, status }: StatusPickerProps) => {
  const mutation = useSetClanStatus(guildId)
  return (
    <ToggleGroup
      type="single"
      value={status}
      disabled={mutation.isPending}
      onValueChange={(value) => {
        if (isStatus(value) && value !== status) mutation.mutate({ clanId, status: value })
      }}
      aria-label="Statut du clan"
      className="flex-wrap"
    >
      {STATUS_ORDER.map((value) => (
        <ToggleGroupItem key={value} value={value}>
          {STATUS_LABELS[value]}
        </ToggleGroupItem>
      ))}
    </ToggleGroup>
  )
}
