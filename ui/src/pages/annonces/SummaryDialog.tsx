// Résumé d'une annonce par un Lead : rédiger, corriger ou retirer (texte vide). Le message Discord suit.

import { NotebookPen } from 'lucide-react'
import { useState } from 'react'
import type { FormEvent } from 'react'

import { useSummarizeAnnonce } from '@/api/queries-annonces'
import type { AnnonceView } from '@/api/types'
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
import { Textarea } from '@/atoms/Textarea'
import { charCount, checkSummary, SUMMARY_MAX, summaryAction } from '@/lib/annonces'
import { Field } from '@/molecules/Field'

export type SummaryDialogProps = { guildId: string; annonce: Pick<AnnonceView, 'id' | 'title' | 'summary'> }

export const SummaryDialog = ({ guildId, annonce }: SummaryDialogProps) => {
  const [open, setOpen] = useState(false)
  const [draft, setDraft] = useState(annonce.summary ?? '')
  const mutation = useSummarizeAnnonce(guildId)
  const checked = checkSummary(draft)
  const action = summaryAction(annonce.summary, draft)

  const submit = (event: FormEvent) => {
    event.preventDefault()
    if (!checked.ok || action === 'none') return
    mutation.mutate({ annonceId: annonce.id, body: { summary: checked.value } }, { onSuccess: () => setOpen(false) })
  }

  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        if (next) setDraft(annonce.summary ?? '')
        setOpen(next)
      }}
    >
      <DialogTrigger asChild>
        <Button size="sm" variant="outline">
          <NotebookPen aria-hidden /> {annonce.summary ? 'Modifier le résumé' : 'Rédiger un résumé'}
        </Button>
      </DialogTrigger>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>Résumé de l’annonce</DialogTitle>
          <DialogDescription>
            {annonce.title} : ce qui change pour le clan, en quelques lignes. Il s’affiche en tête du message Discord.
          </DialogDescription>
        </DialogHeader>
        <form className="grid gap-4" onSubmit={submit}>
          <Field
            label="Résumé pour le clan"
            hint={
              <span className="tabular-nums">
                {charCount(draft.trim())} / {SUMMARY_MAX}
              </span>
            }
            error={checked.ok ? undefined : checked.error}
          >
            {(props) => (
              <Textarea
                {...props}
                rows={6}
                value={draft}
                placeholder="Vide : retire le résumé."
                onChange={(event) => setDraft(event.target.value)}
              />
            )}
          </Field>
          <DialogFooter>
            {action === 'remove' ? (
              <Button type="submit" variant="destructive" disabled={mutation.isPending}>
                Retirer le résumé
              </Button>
            ) : (
              <Button type="submit" disabled={mutation.isPending || !checked.ok || action === 'none'}>
                Enregistrer le résumé
              </Button>
            )}
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  )
}
