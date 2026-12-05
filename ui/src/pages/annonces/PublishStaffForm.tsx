// « Publier une annonce » : embed au nom du bot dans un salon, avec l'aperçu ; mêmes règles que `/annonces publier`.

import { Megaphone } from 'lucide-react'
import { useState } from 'react'
import type { FormEvent } from 'react'

import { usePublishStaffAnnonce } from '@/api/queries-annonces'
import type { ChannelRef, Role, StaffMention } from '@/api/types'
import { Button } from '@/atoms/Button'
import { Input } from '@/atoms/Input'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/atoms/Select'
import { Textarea } from '@/atoms/Textarea'
import {
  checkStaffDraft,
  colorHex,
  DEFAULT_COLOR,
  MENTION_LABELS,
  parseColor,
  STAFF_COLORS,
  STAFF_TEXT_MAX,
  STAFF_TITLE_MAX,
} from '@/lib/annonces-staff'
import type { StaffDraft, StaffErrors } from '@/lib/annonces-staff'
import { cn } from '@/lib/utils'
import { CharCount } from '@/molecules/CharCount'
import { Field } from '@/molecules/Field'
import { StaffEmbed } from '@/pages/annonces/StaffEmbed'

export type PublishStaffFormProps = {
  guildId: string
  /** Salons où le bot peut publier. */
  channels: ChannelRef[]
  /** Rôles à mentionner. */
  roles: Role[]
}

const MENTIONS: StaffMention[] = ['aucune', 'here', 'everyone', 'role']

const blank = (channelId: string): StaffDraft => ({
  channelId,
  title: '',
  text: '',
  color: '',
  imageUrl: '',
  mention: 'aucune',
  roleId: null,
})

/** Mention telle qu'elle apparaîtra au-dessus de l'embed. */
const mentionPreview = (draft: StaffDraft, roles: Role[]): string | null => {
  if (draft.mention === 'here') return '@here'
  if (draft.mention === 'everyone') return '@everyone'
  if (draft.mention === 'role') return `@${roles.find((role) => role.id === draft.roleId)?.name ?? 'rôle'}`
  return null
}

export const PublishStaffForm = ({ guildId, channels, roles }: PublishStaffFormProps) => {
  const [draft, setDraft] = useState<StaffDraft>(() => blank(channels[0]?.id ?? ''))
  const [errors, setErrors] = useState<StaffErrors>({})
  const mutation = usePublishStaffAnnonce(guildId)
  const color = parseColor(draft.color)
  const noChannel = channels.length === 0
  // Salon choisi s'il est toujours proposé, sinon le premier : la liste peut arriver ou changer après coup.
  const channelId = channels.some((channel) => channel.id === draft.channelId)
    ? draft.channelId
    : (channels[0]?.id ?? '')

  const set = (key: 'title' | 'text' | 'color' | 'imageUrl') => (event: { target: { value: string } }) =>
    setDraft((current) => ({ ...current, [key]: event.target.value }))

  const submit = (event: FormEvent) => {
    event.preventDefault()
    const checked = checkStaffDraft({ ...draft, channelId })
    if (!checked.ok) {
      setErrors(checked.errors)
      return
    }
    setErrors({})
    mutation.mutate(checked.value, { onSuccess: () => setDraft(blank(channelId)) })
  }

  return (
    <div className="grid gap-6 lg:grid-cols-2">
      <form className="grid content-start gap-4" onSubmit={submit} noValidate>
        {noChannel && (
          <p className="text-sm text-ink-muted" role="status">
            Le bot ne peut écrire dans aucun salon que vous voyez : donnez-lui « Voir le salon », « Envoyer des messages
            » et « Intégrer des liens » dans le salon des annonces.
          </p>
        )}
        <Field label="Salon" error={errors.channelId}>
          {(props) => (
            <Select
              value={channelId}
              onValueChange={(chosen) => setDraft((current) => ({ ...current, channelId: chosen }))}
              disabled={noChannel}
            >
              <SelectTrigger {...props}>
                <SelectValue placeholder={noChannel ? 'Aucun salon disponible' : 'Choisir un salon'} />
              </SelectTrigger>
              <SelectContent>
                {channels.map((channel) => (
                  <SelectItem key={channel.id} value={channel.id}>
                    #{channel.name}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          )}
        </Field>
        <Field label="Titre" hint={<CharCount value={draft.title} max={STAFF_TITLE_MAX} />} error={errors.title}>
          {(props) => <Input {...props} value={draft.title} onChange={set('title')} />}
        </Field>
        <Field
          label="Texte"
          hint={
            <>
              Markdown Discord : **gras**, listes, liens. <CharCount value={draft.text} max={STAFF_TEXT_MAX} />
            </>
          }
          error={errors.text}
        >
          {(props) => <Textarea {...props} rows={8} value={draft.text} onChange={set('text')} />}
        </Field>
        <fieldset className="grid gap-2">
          <legend className="mb-1.5 text-sm font-medium text-ink-muted">Couleur du bandeau</legend>
          <div className="flex flex-wrap gap-2">
            {STAFF_COLORS.map((item) => (
              <button
                key={item.key}
                type="button"
                aria-label={item.label}
                aria-pressed={color.ok && color.value === item.value}
                className={cn(
                  'tap size-8 rounded-full border-2 border-transparent',
                  color.ok && color.value === item.value && 'border-ink',
                )}
                style={{ background: colorHex(item.value) }}
                onClick={() => setDraft((current) => ({ ...current, color: item.key }))}
              />
            ))}
          </div>
          <Field label="Code couleur" hint="Nom proposé ou code #RRGGBB ; vide : bleu." error={errors.color}>
            {(props) => <Input {...props} value={draft.color} placeholder="#5865F2" onChange={set('color')} />}
          </Field>
        </fieldset>
        <Field
          label="Image (facultatif)"
          hint="Lien direct https://… vers l’image, affichée sous le texte."
          error={errors.imageUrl}
        >
          {(props) => <Input {...props} inputMode="url" value={draft.imageUrl} onChange={set('imageUrl')} />}
        </Field>
        <Field label="Mention" hint={draft.mention === 'aucune' ? undefined : 'Une notification part avec l’annonce.'}>
          {(props) => (
            <Select
              value={draft.mention}
              onValueChange={(mention) => setDraft((current) => ({ ...current, mention: mention as StaffMention }))}
            >
              <SelectTrigger {...props}>
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                {MENTIONS.map((mention) => (
                  <SelectItem key={mention} value={mention}>
                    {MENTION_LABELS[mention]}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          )}
        </Field>
        {draft.mention === 'role' && (
          <Field label="Rôle à mentionner" error={errors.roleId}>
            {(props) => (
              <Select
                value={draft.roleId ?? ''}
                onValueChange={(roleId) => setDraft((current) => ({ ...current, roleId }))}
              >
                <SelectTrigger {...props}>
                  <SelectValue placeholder="Choisir un rôle" />
                </SelectTrigger>
                <SelectContent>
                  {roles.map((role) => (
                    <SelectItem key={role.id} value={role.id}>
                      @{role.name}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            )}
          </Field>
        )}
        <div>
          <Button type="submit" disabled={noChannel || mutation.isPending}>
            <Megaphone aria-hidden /> Publier l’annonce
          </Button>
        </div>
      </form>
      <section aria-label="Aperçu" className="grid content-start gap-2">
        <h3 className="text-sm font-medium text-ink-muted">Aperçu</h3>
        <StaffEmbed
          title={draft.title.trim()}
          color={color.ok ? color.value : DEFAULT_COLOR}
          mention={mentionPreview(draft, roles)}
          imageUrl={draft.imageUrl.trim() || null}
        >
          <p className="whitespace-pre-wrap">{draft.text.trim() || 'Le texte de l’annonce apparaîtra ici.'}</p>
        </StaffEmbed>
        <p className="text-xs text-ink-subtle">La mise en forme Markdown s’applique sur Discord.</p>
      </section>
    </div>
  )
}
