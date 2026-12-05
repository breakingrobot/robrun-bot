// Éditeur de la page publique : publication, nom, logo, texte, effectif, lien « Postuler », avec l'aperçu.

import { useId, useState } from 'react'
import type { FormEvent, ReactNode } from 'react'

import { useSavePublicPage } from '@/api/queries-page-publique'
import type { PublicPageSettings, PublicPageUpdate } from '@/api/types'
import { Button } from '@/atoms/Button'
import { Input } from '@/atoms/Input'
import { Label } from '@/atoms/Label'
import { Switch } from '@/atoms/Switch'
import { Textarea } from '@/atoms/Textarea'
import { checkPublicPage, NAME_MAX, previewOf, TEXT_MAX } from '@/lib/page-publique'
import { CharCount } from '@/molecules/CharCount'
import { Field } from '@/molecules/Field'
import { Section } from '@/molecules/Section'
import { PublicClanCard } from '@/pages/page-publique/PublicClanCard'

export type PublicPageFormProps = {
  guildId: string
  settings: PublicPageSettings
  /** Membre du clan : rien n'est enregistré au nom de quelqu'un qui n'en fait pas partie. */
  canSave: boolean
}

const draftOf = (settings: PublicPageSettings): PublicPageUpdate => ({
  enabled: settings.enabled,
  name: settings.name,
  logoUrl: settings.logoUrl,
  text: settings.text,
  showHeadcount: settings.showHeadcount,
  applyUrl: settings.applyUrl,
})

type ToggleProps = { label: string; checked: boolean; onChange: (checked: boolean) => void; children?: ReactNode }

const Toggle = ({ label, checked, onChange, children }: ToggleProps) => {
  const id = useId()
  return (
    <div className="grid gap-1">
      <div className="flex items-center gap-2">
        <Switch id={id} checked={checked} onCheckedChange={onChange} />
        <Label htmlFor={id}>{label}</Label>
      </div>
      {children && <p className="text-xs text-ink-subtle">{children}</p>}
    </div>
  )
}

export const PublicPageForm = ({ guildId, settings, canSave }: PublicPageFormProps) => {
  const [draft, setDraft] = useState<PublicPageUpdate>(() => draftOf(settings))
  const [error, setError] = useState<string | null>(null)
  const mutation = useSavePublicPage(guildId)

  const set = (key: 'name' | 'logoUrl' | 'text' | 'applyUrl') => (event: { target: { value: string } }) =>
    setDraft((current) => ({ ...current, [key]: event.target.value }))

  const submit = (event: FormEvent) => {
    event.preventDefault()
    const checked = checkPublicPage(draft)
    if (!checked.ok) {
      setError(checked.error)
      return
    }
    setError(null)
    mutation.mutate(checked.value)
  }

  return (
    <div className="grid gap-6 lg:grid-cols-2">
      <Section
        title="Contenu"
        description="Aucune donnée sensible : ni bases, ni cibles, ni serveur de jeu, ni pseudo."
      >
        <form className="grid gap-4" onSubmit={submit} noValidate>
          <Toggle
            label="Publier la page"
            checked={draft.enabled}
            onChange={(enabled) => setDraft((current) => ({ ...current, enabled }))}
          >
            Désactivée, l’adresse répond « page introuvable ».
          </Toggle>
          <Field label="Nom du clan" hint={<CharCount value={draft.name} max={NAME_MAX} />}>
            {(props) => <Input {...props} value={draft.name} placeholder={settings.guildName} onChange={set('name')} />}
          </Field>
          <Field label="Logo (image Discord)" hint="Vide : icône du serveur. Lien https://cdn.discordapp.com/…">
            {(props) => <Input {...props} inputMode="url" value={draft.logoUrl} onChange={set('logoUrl')} />}
          </Field>
          <Field label="Texte de présentation" hint={<CharCount value={draft.text} max={TEXT_MAX} />}>
            {(props) => <Textarea {...props} rows={8} value={draft.text} onChange={set('text')} />}
          </Field>
          <Toggle
            label="Afficher l’effectif"
            checked={draft.showHeadcount}
            onChange={(showHeadcount) => setDraft((current) => ({ ...current, showHeadcount }))}
          >
            Un nombre seulement ({settings.headcount} aujourd’hui), jamais les noms.
          </Toggle>
          <Field label="Lien « Postuler » (invitation Discord)" hint="Vide : pas de bouton. Ex. https://discord.gg/…">
            {(props) => <Input {...props} inputMode="url" value={draft.applyUrl} onChange={set('applyUrl')} />}
          </Field>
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
      </Section>
      <Section
        className="mt-0"
        title="Aperçu"
        description={draft.enabled ? 'Publiée après enregistrement.' : 'Non publiée.'}
      >
        <PublicClanCard page={previewOf({ ...settings, ...draft })} heading="h2" />
      </Section>
    </div>
  )
}
