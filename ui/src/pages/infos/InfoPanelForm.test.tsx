// Formulaire d'un panneau d'information : aperçu fidèle à Discord, saisie vérifiée avant l'envoi.

import { screen } from '@testing-library/react'
import { userEvent } from '@testing-library/user-event'
import { toast } from 'sonner'
import { describe, expect, it, vi } from 'vitest'

import { infoPanelsQuery } from '@/api/queries-infos'
import type { InfoPanel } from '@/api/types'
import { InfoPanelForm } from '@/pages/infos/InfoPanelForm'
import { createTestQueryClient, jsonResponse, renderInGuild, TEST_GUILD } from '@/test/render'

const panel = (kind: InfoPanel['kind']): InfoPanel => ({
  kind,
  label: kind === 'reglement' ? 'Règlement' : 'Recrutement',
  channelId: null,
  channelName: null,
  title: '',
  body: '',
  imageUrl: '',
  footer: '',
  open: true,
  defaultTitle: kind === 'reglement' ? '📜 Règlement du serveur' : '📝 Le clan recrute !',
  defaultBody: 'Texte par défaut',
  defaultFooter: kind === 'reglement' ? 'En restant sur le serveur, tu acceptes ce règlement.' : null,
  updatedAt: null,
  updatedBy: null,
  published: false,
  publishProblem: null,
})

const board = { panels: [], acceptRole: null, acceptances: { total: 0, recent: [] }, ticketsEnabled: true }

describe('formulaire d’un panneau d’information', () => {
  it('enregistre le règlement rédigé, aperçu compris', async () => {
    const user = userEvent.setup()
    const fetchMock = vi.fn<typeof fetch>(() => jsonResponse(board))
    vi.stubGlobal('fetch', fetchMock)
    renderInGuild(<InfoPanelForm guildId={TEST_GUILD.id} panel={panel('reglement')} canSave />)

    // Sans saisie, l'aperçu montre les textes par défaut et le bouton « J'accepte ».
    expect(screen.getByText('📜 Règlement du serveur', { selector: 'figcaption' })).toBeVisible()
    expect(screen.getByText('✅ J’accepte')).toBeVisible()

    await user.type(screen.getByLabelText('Titre'), 'Les règles')
    await user.type(screen.getByLabelText('Texte'), 'Respect.')
    expect(screen.getByText('Les règles', { selector: 'figcaption' })).toBeVisible()

    await user.click(screen.getByRole('button', { name: 'Enregistrer' }))
    const [url, init] = fetchMock.mock.calls[0] ?? []
    expect([url, init?.method]).toStrictEqual([`/api/guilds/${TEST_GUILD.id}/infos/reglement`, 'PUT'])
    expect(JSON.parse(String(init?.body))).toStrictEqual({
      title: 'Les règles',
      body: 'Respect.',
      imageUrl: '',
      footer: '',
      open: true,
    })
  })

  it('dit comment publier un panneau sans salon', () => {
    renderInGuild(<InfoPanelForm guildId={TEST_GUILD.id} panel={panel('reglement')} canSave />)
    expect(screen.getByText(/\/config infos reglement:#…/u)).toBeVisible()
  })

  it('signale un panneau que le bot ne peut pas publier, ou plus mettre à jour', () => {
    const problem =
      'Le bot ne peut pas publier le panneau Règlement dans #règlement : il lui manque « Envoyer des messages ». Donnez ce droit à son rôle dans le salon ou sa catégorie.'
    const blocked = { ...panel('reglement'), channelId: '55', channelName: 'règlement', publishProblem: problem }
    const { unmount } = renderInGuild(<InfoPanelForm guildId={TEST_GUILD.id} panel={blocked} canSave />)
    expect(screen.getByRole('status')).toHaveTextContent(`Panneau non publié. ${problem}`)
    expect(screen.queryByText('Publié dans #règlement.')).toBeNull()
    unmount()

    renderInGuild(<InfoPanelForm guildId={TEST_GUILD.id} panel={{ ...blocked, published: true }} canSave />)
    expect(screen.getByRole('status')).toHaveTextContent(/^Panneau pas à jour\./u)
  })

  it('garde l’avertissement venu de Discord : la réponse remplace le cache, sans rechargement', async () => {
    const user = userEvent.setup()
    const refused = 'Discord a refusé de mettre à jour le panneau Règlement dans #règlement : vérifiez les droits.'
    const saved = { ...board, panels: [{ ...panel('reglement'), published: true, publishProblem: refused }] }
    const fetchMock = vi.fn<typeof fetch>(() => jsonResponse(saved))
    vi.stubGlobal('fetch', fetchMock)
    const warning = vi.spyOn(toast, 'warning')
    const success = vi.spyOn(toast, 'success')
    const client = createTestQueryClient()
    const key = infoPanelsQuery(TEST_GUILD.id).queryKey
    client.setQueryData(key, { ...board, panels: [panel('reglement')] })
    renderInGuild(<InfoPanelForm guildId={TEST_GUILD.id} panel={panel('reglement')} canSave />, client)

    await user.click(screen.getByRole('button', { name: 'Enregistrer' }))
    await vi.waitFor(() => expect(client.getQueryData(key)).toStrictEqual(saved))
    expect(fetchMock).toHaveBeenCalledOnce()
    expect(warning).toHaveBeenCalledWith(`Panneau enregistré, mais pas à jour sur Discord : ${refused}`)
    expect(success).not.toHaveBeenCalled()
  })

  it('ferme le recrutement : plus de bouton « Candidater » dans l’aperçu', async () => {
    const user = userEvent.setup()
    renderInGuild(<InfoPanelForm guildId={TEST_GUILD.id} panel={panel('recrutement')} canSave />)
    expect(screen.getByText('📝 Candidater (MP au bot)')).toBeVisible()
    expect(screen.queryByLabelText('Pied de page')).toBeNull()

    await user.click(screen.getByRole('switch', { name: 'Recrutement ouvert' }))
    expect(screen.getByText('🔒 Recrutement fermé')).toBeVisible()
    expect(screen.queryByText('📝 Candidater (MP au bot)')).toBeNull()
  })

  it('refuse une image hors https sans rien envoyer, et rien hors du clan', async () => {
    const user = userEvent.setup()
    const fetchMock = vi.fn<typeof fetch>()
    vi.stubGlobal('fetch', fetchMock)
    const { unmount } = renderInGuild(<InfoPanelForm guildId={TEST_GUILD.id} panel={panel('reglement')} canSave />)
    await user.type(screen.getByLabelText('Image'), 'http://exemple.fr/a.png')
    await user.click(screen.getByRole('button', { name: 'Enregistrer' }))
    expect(screen.getByRole('alert')).toHaveTextContent('https://')
    expect(fetchMock).not.toHaveBeenCalled()
    unmount()

    renderInGuild(<InfoPanelForm guildId={TEST_GUILD.id} panel={panel('reglement')} canSave={false} />)
    expect(screen.getByRole('button', { name: 'Enregistrer' })).toBeDisabled()
  })
})
