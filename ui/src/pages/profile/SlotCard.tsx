// Créneau horaire habituel, affiché sur le tableau des équipes (« 21 h - 1 h »).

import { useState } from 'react'
import type { FormEvent } from 'react'

import { useSetSlot } from '@/api/queries-clan'
import type { MemberSheet } from '@/api/types'
import { Button } from '@/atoms/Button'
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/atoms/Card'
import { Input } from '@/atoms/Input'
import { LIMITS } from '@/lib/clan'
import { hasPerm } from '@/lib/guild'
import { useGuild } from '@/lib/guild-context'

export type SlotCardProps = { sheet: MemberSheet }

export const SlotCard = ({ sheet }: SlotCardProps) => {
  const { guild } = useGuild()
  const [slot, setSlot] = useState(sheet.slot ?? '')
  const mutation = useSetSlot(guild.id, sheet.member.id)
  const editable = guild.inGroup && (sheet.me || hasPerm(guild, 'equipe.gerer'))
  const submit = (event: FormEvent) => {
    event.preventDefault()
    mutation.mutate(slot.trim())
  }
  return (
    <Card>
      <CardHeader>
        <CardTitle>Créneau habituel</CardTitle>
        <CardDescription>
          Quand {sheet.me ? 'vous jouez' : 'ce membre joue'} d’habitude : aide à composer les trios.
        </CardDescription>
      </CardHeader>
      <CardContent>
        {editable ? (
          <form className="flex gap-2" onSubmit={submit}>
            <Input
              aria-label="Créneau habituel"
              placeholder="21 h - 1 h, week-end…"
              maxLength={LIMITS.slot}
              value={slot}
              onChange={(event) => setSlot(event.target.value)}
            />
            <Button type="submit" variant="outline" disabled={mutation.isPending || slot.trim() === (sheet.slot ?? '')}>
              Enregistrer
            </Button>
          </form>
        ) : (
          <p className="text-sm text-ink">{sheet.slot ?? <span className="text-ink-subtle">Non renseigné</span>}</p>
        )}
      </CardContent>
    </Card>
  )
}
