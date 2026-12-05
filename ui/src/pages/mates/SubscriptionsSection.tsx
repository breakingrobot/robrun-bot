// Abonnements de la personne connectée : appelée sur Discord à chaque nouvelle recherche des activités cochées.

import { useId } from 'react'

import { useSetMatesSubscriptions } from '@/api/queries-mates'
import type { MatesActivity } from '@/api/types'
import { Checkbox } from '@/atoms/Checkbox'
import { Label } from '@/atoms/Label'
import { toggleCode } from '@/lib/mates'
import { Section } from '@/molecules/Section'

export type SubscriptionsSectionProps = {
  guildId: string
  activities: MatesActivity[]
  subscriptions: string[]
}

export const SubscriptionsSection = ({ guildId, activities, subscriptions }: SubscriptionsSectionProps) => {
  const ids = useId()
  const mutation = useSetMatesSubscriptions(guildId)
  return (
    <Section
      id="abonnements"
      title="Mes abonnements"
      description="Vous êtes appelé sur Discord à chaque nouvelle recherche des activités cochées."
    >
      <ul className="grid gap-2 sm:grid-cols-2 lg:grid-cols-3">
        {activities.map((activity) => {
          const id = `${ids}-${activity.code}`
          return (
            <li key={activity.code} className="flex items-center gap-2 rounded-xl border bg-card px-4 py-2.5 shadow-xs">
              <Checkbox
                id={id}
                checked={subscriptions.includes(activity.code)}
                disabled={mutation.isPending}
                onCheckedChange={() => mutation.mutate(toggleCode(subscriptions, activity.code))}
              />
              <Label htmlFor={id}>
                {activity.emoji} {activity.label}
              </Label>
            </li>
          )
        })}
      </ul>
    </Section>
  )
}
