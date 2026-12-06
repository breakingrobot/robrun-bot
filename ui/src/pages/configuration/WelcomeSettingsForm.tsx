// Réglages de l'accueil : salon et contenu du message de bienvenue, salons cités, départs, avec l'aperçu.

import { useId, useState } from 'react'
import type { FormEvent } from 'react'

import { useSaveWelcomeSettings } from '@/api/queries-reglages-accueil'
import type { WelcomeChannel, WelcomeSettings, WelcomeUpdate } from '@/api/types'
import { Button } from '@/atoms/Button'
import { Input } from '@/atoms/Input'
import { Label } from '@/atoms/Label'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/atoms/Select'
import { Switch } from '@/atoms/Switch'
import { Textarea } from '@/atoms/Textarea'
import { checkWelcome, TEXT_MAX, welcomePreview } from '@/lib/reglages-accueil'
import { CharCount } from '@/molecules/CharCount'
import { Field } from '@/molecules/Field'
import { WelcomePreviewCard } from '@/pages/configuration/WelcomePreviewCard'

export type WelcomeSettingsFormProps = {
  guildId: string
  settings: WelcomeSettings
  /** Nom et avatar de la personne connectée, pour l'aperçu. */
  viewer: { name: string; avatarUrl: string | null }
}

type ChannelKey = 'channelId' | 'rulesChannelId' | 'applyChannelId' | 'generalChannelId' | 'leaveChannelId'

/** Radix refuse une valeur vide : « aucun salon ». */
const NONE = 'aucun'

const CHANNELS: { key: ChannelKey; label: string; none: string }[] = [
  { key: 'channelId', label: 'Salon de bienvenue', none: 'Aucun (pas de message de bienvenue)' },
  { key: 'rulesChannelId', label: 'Salon du règlement', none: 'Non cité' },
  { key: 'applyChannelId', label: 'Salon des candidatures', none: 'Non cité' },
  { key: 'generalChannelId', label: 'Salon de discussion', none: 'Non cité' },
  { key: 'leaveChannelId', label: 'Salon des départs', none: 'Salon de bienvenue' },
]

const draftOf = (settings: WelcomeSettings): WelcomeUpdate => ({
  channelId: settings.channelId,
  text: settings.text,
  imageUrl: settings.imageUrl,
  rulesChannelId: settings.rulesChannelId,
  applyChannelId: settings.applyChannelId,
  generalChannelId: settings.generalChannelId,
  leaveChannelId: settings.leaveChannelId,
  leaveEnabled: settings.leaveEnabled,
})

type ChannelSelectProps = {
  label: string
  none: string
  value: string
  channels: WelcomeChannel[]
  onChange: (value: string) => void
}

const ChannelSelect = ({ label, none, value, channels, onChange }: ChannelSelectProps) => (
  <Field label={label}>
    {(props) => (
      <Select value={value || NONE} onValueChange={(next) => onChange(next === NONE ? '' : next)}>
        <SelectTrigger {...props}>
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          <SelectItem value={NONE}>{none}</SelectItem>
          {/* Salon réglé puis supprimé : montré tel quel, à remplacer. */}
          {value && !channels.some((channel) => channel.id === value) && (
            <SelectItem value={value}>#salon supprimé</SelectItem>
          )}
          {channels.map((channel) => (
            <SelectItem key={channel.id} value={channel.id}>
              #{channel.name}
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
    )}
  </Field>
)

export const WelcomeSettingsForm = ({ guildId, settings, viewer }: WelcomeSettingsFormProps) => {
  const [draft, setDraft] = useState<WelcomeUpdate>(() => draftOf(settings))
  const [error, setError] = useState<string | null>(null)
  const mutation = useSaveWelcomeSettings(guildId)
  const leaveId = useId()

  const set = (key: 'text' | 'imageUrl') => (event: { target: { value: string } }) =>
    setDraft((current) => ({ ...current, [key]: event.target.value }))

  const submit = (event: FormEvent) => {
    event.preventDefault()
    const checked = checkWelcome(draft)
    if (!checked.ok) {
      setError(checked.error)
      return
    }
    setError(null)
    mutation.mutate(checked.value)
  }

  return (
    <div className="grid gap-6 lg:grid-cols-2">
      {settings.postProblems.length > 0 && (
        <ul className="grid gap-1 text-sm text-danger lg:col-span-2" role="status" aria-label="Droits du bot">
          {settings.postProblems.map((problem) => (
            <li key={problem}>{problem}</li>
          ))}
        </ul>
      )}
      <form className="grid gap-4" onSubmit={submit} noValidate aria-label="Réglages de l’accueil">
        {CHANNELS.slice(0, 1).map(({ key, label, none }) => (
          <ChannelSelect
            key={key}
            label={label}
            none={none}
            value={draft[key]}
            channels={settings.channels}
            onChange={(value) => setDraft((current) => ({ ...current, [key]: value }))}
          />
        ))}
        <Field label="Texte d’introduction" hint={<CharCount value={draft.text} max={TEXT_MAX} />}>
          {(props) => (
            <Textarea
              {...props}
              rows={4}
              value={draft.text}
              placeholder={settings.defaultText}
              onChange={set('text')}
            />
          )}
        </Field>
        <Field
          label="Image en grand (lien https)"
          hint="Vide : pas d’image. Une image Discord s’affiche dans l’aperçu."
        >
          {(props) => <Input {...props} inputMode="url" value={draft.imageUrl} onChange={set('imageUrl')} />}
        </Field>
        <div className="grid gap-4 sm:grid-cols-2">
          {CHANNELS.slice(1).map(({ key, label, none }) => (
            <ChannelSelect
              key={key}
              label={label}
              none={none}
              value={draft[key]}
              channels={settings.channels}
              onChange={(value) => setDraft((current) => ({ ...current, [key]: value }))}
            />
          ))}
        </div>
        <div className="flex items-center gap-2">
          <Switch
            id={leaveId}
            checked={draft.leaveEnabled}
            onCheckedChange={(leaveEnabled) => setDraft((current) => ({ ...current, leaveEnabled }))}
          />
          <Label htmlFor={leaveId}>Messages de départ</Label>
        </div>
        {error && (
          <p className="text-sm text-danger" role="alert">
            {error}
          </p>
        )}
        <div>
          <Button type="submit" disabled={mutation.isPending}>
            Enregistrer
          </Button>
        </div>
      </form>
      <WelcomePreviewCard
        preview={welcomePreview({ ...settings, ...draft }, viewer.name)}
        avatarUrl={viewer.avatarUrl}
      />
    </div>
  )
}
