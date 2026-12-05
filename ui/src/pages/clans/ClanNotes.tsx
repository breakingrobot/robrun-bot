// Notes du staff sur un clan : lues à partir de Soldat, écrites et retirées par les Lieutenants (journal du staff).

import { Trash2 } from 'lucide-react'
import { useState } from 'react'
import type { FormEvent } from 'react'

import { useAddClanNote, useDeleteClanNote } from '@/api/queries-clans'
import type { ClanNoteView } from '@/api/types'
import { Button } from '@/atoms/Button'
import { Textarea } from '@/atoms/Textarea'
import { NOTE_MAX } from '@/lib/clans'
import { formatDateTime } from '@/lib/format'
import { CharCount } from '@/molecules/CharCount'
import { Section } from '@/molecules/Section'

export type ClanNotesProps = { guildId: string; clanId: string; notes: ClanNoteView[]; canWrite: boolean }

export const ClanNotes = ({ guildId, clanId, notes, canWrite }: ClanNotesProps) => {
  const [body, setBody] = useState('')
  const add = useAddClanNote(guildId)
  const remove = useDeleteClanNote(guildId)
  const text = body.trim()

  const submit = (event: FormEvent) => {
    event.preventDefault()
    if (text === '') return
    add.mutate({ clanId, body: text }, { onSuccess: () => setBody('') })
  }

  return (
    <Section id="notes" title="Notes du staff">
      {canWrite && (
        <form className="grid gap-2" onSubmit={submit}>
          <Textarea
            value={body}
            maxLength={NOTE_MAX}
            rows={3}
            aria-label="Nouvelle note"
            placeholder="Base repérée, horaires, alliances…"
            onChange={(event) => setBody(event.target.value)}
          />
          <div className="flex items-center justify-between gap-2">
            <CharCount value={body} max={NOTE_MAX} />
            <Button type="submit" size="sm" disabled={add.isPending || text === ''}>
              Ajouter la note
            </Button>
          </div>
        </form>
      )}
      {notes.length === 0 ? (
        <p className="text-sm text-ink-muted">Aucune note sur ce clan.</p>
      ) : (
        <ul className="grid gap-2">
          {notes.map((note) => (
            <li key={note.id} className="grid gap-1 rounded-xl border bg-card px-4 py-2.5 text-sm shadow-xs">
              <p className="whitespace-pre-line text-ink">{note.body}</p>
              <div className="flex items-center justify-between gap-2 text-xs text-ink-subtle">
                <span>
                  {note.author.name} · {formatDateTime(note.createdAt)}
                </span>
                {canWrite && (
                  <Button
                    size="sm"
                    variant="ghost"
                    className="tap"
                    disabled={remove.isPending}
                    aria-label="Retirer la note"
                    onClick={() => remove.mutate({ clanId, noteId: note.id })}
                  >
                    <Trash2 aria-hidden />
                  </Button>
                )}
              </div>
            </li>
          ))}
        </ul>
      )}
    </Section>
  )
}
