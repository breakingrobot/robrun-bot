// Compte Steam d'un membre : lier (connexion Steam), masquer, délier ; liaison de secours par un Lead.

import { BadgeCheck, ExternalLink, Link2, Unlink } from 'lucide-react'
import { useState } from 'react'
import type { FormEvent } from 'react'

import { steamLinkHref, useLinkSteamFor, useSetSteamHidden, useUndoableUnlinkSteam } from '@/api/queries-clan'
import type { MemberSheet } from '@/api/types'
import { Button } from '@/atoms/Button'
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/atoms/Card'
import { Input } from '@/atoms/Input'
import { Label } from '@/atoms/Label'
import { Switch } from '@/atoms/Switch'
import { hasPerm } from '@/lib/guild'
import { useGuild } from '@/lib/guild-context'

export type SteamCardProps = { sheet: MemberSheet }

export const SteamCard = ({ sheet }: SteamCardProps) => {
  const { guild } = useGuild()
  const userId = sheet.member.id
  const [profile, setProfile] = useState('')
  const hide = useSetSteamHidden(guild.id, userId)
  const linkFor = useLinkSteamFor(guild.id, userId)
  const unlink = useUndoableUnlinkSteam(guild.id, userId)
  const staff = hasPerm(guild, 'steam.lier_autrui') && !sheet.me
  const { steam } = sheet
  const submit = (event: FormEvent) => {
    event.preventDefault()
    if (profile.trim()) linkFor.mutate(profile.trim(), { onSuccess: () => setProfile('') })
  }
  return (
    <Card>
      <CardHeader>
        <CardTitle>Compte Steam</CardTitle>
        <CardDescription>Le bot s’en sert pour savoir qui est en jeu et compter le temps de jeu.</CardDescription>
      </CardHeader>
      <CardContent className="grid gap-4">
        {steam ? (
          <div className="flex flex-wrap items-center gap-2 text-sm">
            <a
              href={steam.profileUrl}
              target="_blank"
              rel="noreferrer"
              className="tap inline-flex items-center gap-1 font-medium text-ink hover:text-brand"
            >
              {steam.personaName ?? steam.steamId}
              <ExternalLink className="size-3.5" aria-hidden />
            </a>
            {steam.verified ? (
              <span className="inline-flex items-center gap-1 text-staff">
                <BadgeCheck className="size-4" aria-hidden /> Lié par la connexion Steam
              </span>
            ) : (
              <span className="text-ink-muted">Lié en secours par le staff</span>
            )}
          </div>
        ) : (
          <p className="text-sm text-ink-muted">
            {sheet.linked ? 'Compte masqué aux autres membres.' : 'Aucun compte lié.'}
          </p>
        )}
        {sheet.me && guild.inGroup && (
          <div className="flex flex-wrap items-center gap-3">
            {sheet.linked ? (
              <>
                <div className="flex items-center gap-2">
                  <Switch
                    id="steam-masque"
                    checked={steam?.hidden ?? false}
                    disabled={hide.isPending}
                    onCheckedChange={(hidden) => hide.mutate(hidden)}
                  />
                  <Label htmlFor="steam-masque">Masquer aux autres membres</Label>
                </div>
                <Button size="sm" variant="ghost" className="ml-auto text-danger" onClick={unlink}>
                  <Unlink aria-hidden /> Délier
                </Button>
              </>
            ) : (
              <Button asChild size="sm">
                <a href={steamLinkHref(guild.id)}>
                  <Link2 aria-hidden /> Lier mon compte Steam
                </a>
              </Button>
            )}
          </div>
        )}
        {sheet.me && sheet.linked && (
          <p className="text-xs text-ink-subtle">
            Délier efface le temps de jeu enregistré. Le staff voit toujours un compte masqué.
          </p>
        )}
        {staff && (
          <form className="grid gap-2 border-t pt-4" onSubmit={submit}>
            <Label htmlFor="steam-secours">Liaison de secours (Leads)</Label>
            <div className="flex gap-2">
              <Input
                id="steam-secours"
                placeholder="Lien du profil ou SteamID64"
                value={profile}
                onChange={(event) => setProfile(event.target.value)}
              />
              <Button type="submit" variant="outline" disabled={linkFor.isPending || !profile.trim()}>
                {sheet.linked ? 'Remplacer' : 'Lier'}
              </Button>
            </div>
            {sheet.linked && (
              <Button
                type="button"
                size="sm"
                variant="ghost"
                className="justify-self-start text-danger"
                onClick={unlink}
              >
                <Unlink aria-hidden /> Délier ce compte
              </Button>
            )}
          </form>
        )}
      </CardContent>
    </Card>
  )
}
