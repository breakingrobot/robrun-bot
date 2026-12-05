import { Link } from '@tanstack/react-router'
import { Maximize, Minimize, X } from 'lucide-react'
import { useEffect, useState } from 'react'

import { Button } from '@/atoms/Button'

export type WarToolbarProps = { guildId: string; guildName: string }

/** Plein écran du navigateur, ou retour à la fenêtre ; un refus du navigateur est sans effet. */
const toggleFullscreen = async () => {
  try {
    await (document.fullscreenElement ? document.exitFullscreen() : document.documentElement.requestFullscreen())
  } catch {
    // Refusé (geste requis, réglage du navigateur) : on reste dans la fenêtre.
  }
}

/** Barre discrète : nom du serveur, plein écran du navigateur, retour aux ops. */
export const WarToolbar = ({ guildId, guildName }: WarToolbarProps) => {
  const [full, setFull] = useState(() => document.fullscreenElement !== null)
  useEffect(() => {
    const sync = () => setFull(document.fullscreenElement !== null)
    document.addEventListener('fullscreenchange', sync)
    return () => document.removeEventListener('fullscreenchange', sync)
  }, [])
  return (
    <div className="flex items-center gap-2 text-sm text-ink-muted">
      <span className="min-w-0 flex-1 truncate">Écran de guerre · {guildName}</span>
      {/* Safari sur iPhone n'a pas le plein écran : pas de bouton inutile. */}
      {document.fullscreenEnabled && (
        <Button type="button" size="sm" variant="ghost" className="tap" onClick={() => void toggleFullscreen()}>
          {full ? <Minimize aria-hidden /> : <Maximize aria-hidden />}
          {full ? 'Quitter le plein écran' : 'Plein écran'}
        </Button>
      )}
      <Button asChild size="sm" variant="ghost" className="tap">
        <Link to="/serveurs/$guildId/ops" params={{ guildId }}>
          <X aria-hidden /> Fermer
        </Link>
      </Button>
    </div>
  )
}
