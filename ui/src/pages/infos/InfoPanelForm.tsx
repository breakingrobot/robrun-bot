// Formulaire d'un panneau d'information : titre, texte, image, pied (règlement), état (recrutement), avec l'aperçu.

import { useId, useState } from 'react'
import type { FormEvent } from 'react'

import { useSaveInfoPanel } from '@/api/queries-infos'
import type { InfoPanel, InfoPanelUpdate } from '@/api/types'
import { Button } from '@/atoms/Button'
import { Input } from '@/atoms/Input'
import { Label } from '@/atoms/Label'
import { Switch } from '@/atoms/Switch'
import { Textarea } from '@/atoms/Textarea'
import { blockedLabel, BODY_MAX, checkInfoPanel, FOOTER_MAX, shownPanel, TITLE_MAX } from '@/lib/infos'
import { CharCount } from '@/molecules/CharCount'
import { Field } from '@/molecules/Field'
import { Section } from '@/molecules/Section'
import { InfoPanelPreview } from '@/pages/infos/InfoPanelPreview'

export type InfoPanelFormProps = {
  guildId: string
  panel: InfoPanel
  /** Membre du clan : rien n'est enregistré au nom de quelqu'un qui n'en fait pas partie. */
  canSave: boolean
}

const draftOf = (panel: InfoPanel): InfoPanelUpdate => ({
  title: panel.title,
  body: panel.body,
  imageUrl: panel.imageUrl,
  footer: panel.footer,
  open: panel.open,
})

const where = (panel: InfoPanel) => {
  if (!panel.channelId) return `Non publié : réglez son salon sur Discord avec /config infos ${panel.kind}:#…`
  const channel = `#${panel.channelName ?? panel.channelId}`
  return panel.publishProblem ? `Salon : ${channel}.` : `Publié dans ${channel}.`
}

export const InfoPanelForm = ({ guildId, panel, canSave }: InfoPanelFormProps) => {
  const [draft, setDraft] = useState<InfoPanelUpdate>(() => draftOf(panel))
  const [error, setError] = useState<string | null>(null)
  const mutation = useSaveInfoPanel(guildId, panel.kind)
  const switchId = useId()

  const set = (key: 'title' | 'body' | 'imageUrl' | 'footer') => (event: { target: { value: string } }) =>
    setDraft((current) => ({ ...current, [key]: event.target.value }))

  const submit = (event: FormEvent) => {
    event.preventDefault()
    const checked = checkInfoPanel(panel.kind, draft)
    if (!checked.ok) {
      setError(checked.error)
      return
    }
    setError(null)
    mutation.mutate(checked.value)
  }

  return (
    <Section title={panel.label} description={where(panel)} id={`panneau-${panel.kind}`}>
      {panel.publishProblem && (
        <p className="mb-4 text-sm text-danger" role="status">
          {blockedLabel(panel)} {panel.publishProblem}
        </p>
      )}
      <div className="grid gap-6 lg:grid-cols-2">
        <form className="grid gap-4" onSubmit={submit} noValidate aria-label={`Panneau ${panel.label}`}>
          {panel.kind === 'recrutement' && (
            <div className="flex items-center gap-2">
              <Switch
                id={switchId}
                checked={draft.open}
                onCheckedChange={(open) => setDraft((current) => ({ ...current, open }))}
              />
              <Label htmlFor={switchId}>Recrutement ouvert</Label>
            </div>
          )}
          <Field label="Titre" hint={<CharCount value={draft.title} max={TITLE_MAX} />}>
            {(props) => (
              <Input {...props} value={draft.title} placeholder={panel.defaultTitle} onChange={set('title')} />
            )}
          </Field>
          <Field
            label="Texte"
            hint={
              <>
                Markdown Discord. Vide : texte par défaut. <CharCount value={draft.body} max={BODY_MAX} />
              </>
            }
          >
            {(props) => (
              <Textarea {...props} rows={8} value={draft.body} placeholder={panel.defaultBody} onChange={set('body')} />
            )}
          </Field>
          <Field label="Image" hint="Facultatif : lien https:// vers une image.">
            {(props) => <Input {...props} inputMode="url" value={draft.imageUrl} onChange={set('imageUrl')} />}
          </Field>
          {panel.kind === 'reglement' && (
            <Field label="Pied de page" hint={<CharCount value={draft.footer} max={FOOTER_MAX} />}>
              {(props) => (
                <Input
                  {...props}
                  value={draft.footer}
                  placeholder={panel.defaultFooter ?? ''}
                  onChange={set('footer')}
                />
              )}
            </Field>
          )}
          {error && (
            <p className="text-sm text-danger" role="alert">
              {error}
            </p>
          )}
          {!canSave && (
            <p className="text-sm text-ink-muted">
              Vous n’avez pas le rôle membre du clan : rien n’est enregistré à votre nom.
            </p>
          )}
          <div>
            <Button type="submit" disabled={!canSave || mutation.isPending}>
              Enregistrer
            </Button>
          </div>
        </form>
        <InfoPanelPreview shown={shownPanel(panel, draft)} imageUrl={draft.imageUrl} />
      </div>
    </Section>
  )
}
