// Lancer une recherche de mates : activité prédéfinie, taille du groupe (celle de l'activité par défaut), précision.

import { Gamepad2 } from 'lucide-react'
import { useId, useState } from 'react'
import type { FormEvent } from 'react'

import { useLaunchMatesSearch } from '@/api/queries-mates'
import type { MatesBoard } from '@/api/types'
import { Button } from '@/atoms/Button'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from '@/atoms/Dialog'
import { Input } from '@/atoms/Input'
import { ToggleGroup, ToggleGroupItem } from '@/atoms/ToggleGroup'
import { checkSearch, NOTE_MAX } from '@/lib/mates'
import type { SearchDraft } from '@/lib/mates'
import { CharCount } from '@/molecules/CharCount'
import { Field } from '@/molecules/Field'

export type NewSearchDialogProps = {
  guildId: string
  board: Pick<MatesBoard, 'activities' | 'groupMin' | 'groupMax' | 'mySearchId'>
}

const EMPTY: SearchDraft = { activity: '', size: '', note: '' }

export const NewSearchDialog = ({ guildId, board }: NewSearchDialogProps) => {
  const [open, setOpen] = useState(false)
  const [draft, setDraft] = useState<SearchDraft>(EMPTY)
  const [error, setError] = useState<string | null>(null)
  const mutation = useLaunchMatesSearch(guildId)
  const ids = useId()
  const sizes = Array.from({ length: board.groupMax - board.groupMin + 1 }, (_, i) => String(board.groupMin + i))

  const change = (next: boolean) => {
    setOpen(next)
    if (next) {
      setDraft(EMPTY)
      setError(null)
    }
  }

  const pick = (code: string) => {
    const activity = board.activities.find((item) => item.code === code)
    if (activity) setDraft((current) => ({ ...current, activity: code, size: String(activity.size) }))
  }

  const submit = (event: FormEvent) => {
    event.preventDefault()
    const checked = checkSearch(draft, board.activities, board.groupMin, board.groupMax)
    if (!checked.ok) {
      setError(checked.error)
      return
    }
    setError(null)
    mutation.mutate(checked.value, { onSuccess: () => setOpen(false) })
  }

  const busy = board.mySearchId !== null
  return (
    <Dialog open={open} onOpenChange={change}>
      <DialogTrigger asChild>
        <Button disabled={busy} title={busy ? 'Vous êtes déjà dans une recherche en cours.' : undefined}>
          <Gamepad2 aria-hidden /> Chercher des mates
        </Button>
      </DialogTrigger>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>Chercher des mates</DialogTitle>
          <DialogDescription>
            La recherche est publiée sur Discord et les abonnés de l’activité sont appelés. Un vocal s’ouvre quand le
            groupe est complet ; sans groupe complet, elle se termine au bout d’une heure.
          </DialogDescription>
        </DialogHeader>
        <form className="grid gap-4" onSubmit={submit} noValidate>
          <div className="grid gap-2">
            <span id={`${ids}-activite`} className="text-sm font-medium text-ink-muted">
              Activité
            </span>
            <ToggleGroup
              type="single"
              value={draft.activity}
              onValueChange={pick}
              aria-labelledby={`${ids}-activite`}
              className="flex-wrap justify-start"
            >
              {board.activities.map((activity) => (
                <ToggleGroupItem key={activity.code} value={activity.code}>
                  {activity.emoji} {activity.label}
                </ToggleGroupItem>
              ))}
            </ToggleGroup>
          </div>
          <div className="grid gap-2">
            <span id={`${ids}-taille`} className="text-sm font-medium text-ink-muted">
              Joueurs, vous compris
            </span>
            <ToggleGroup
              type="single"
              value={draft.size}
              onValueChange={(size) => setDraft((current) => ({ ...current, size }))}
              aria-labelledby={`${ids}-taille`}
              className="justify-start"
            >
              {sizes.map((size) => (
                <ToggleGroupItem key={size} value={size}>
                  {size} joueurs
                </ToggleGroupItem>
              ))}
            </ToggleGroup>
          </div>
          <Field label="Précision (facultatif)" hint={<CharCount value={draft.note} max={NOTE_MAX} />}>
            {(props) => (
              <Input
                {...props}
                value={draft.note}
                maxLength={NOTE_MAX}
                placeholder="Banque, ramenez des perceuses…"
                onChange={(event) => setDraft((current) => ({ ...current, note: event.target.value }))}
              />
            )}
          </Field>
          {error && (
            <p className="text-sm text-danger" role="alert">
              {error}
            </p>
          )}
          <DialogFooter>
            <Button type="submit" disabled={mutation.isPending}>
              Lancer la recherche
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  )
}
