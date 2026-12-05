import type { TimerBoard } from '@/api/types'
import { useNow } from '@/hooks/use-now'
import { SettingsSection } from '@/pages/minuteurs/SettingsSection'
import { StartTimerSection } from '@/pages/minuteurs/StartTimerSection'
import { TimerList } from '@/pages/minuteurs/TimerList'
import { UpgradesSection } from '@/pages/minuteurs/UpgradesSection'

export type MinuteursViewProps = {
  guildId: string
  board: TimerBoard
  /** Membre du clan : lancer, relancer, mémoriser ses améliorations. */
  canAct: boolean
  /** Lien vers les fiches (`membre.fiche`). */
  sheets: string | undefined
}

export const MinuteursView = ({ guildId, board, canAct, sheets }: MinuteursViewProps) => {
  // Les comptes à rebours se lisent à la seconde.
  const now = useNow(1000)
  return (
    <>
      <StartTimerSection guildId={guildId} kinds={board.kinds} canAct={canAct} />
      <TimerList
        guildId={guildId}
        id="mes-minuteurs"
        title="Mes minuteurs"
        description={`${board.maxActive} minuteurs en cours au plus. Les minuteurs terminés restent deux jours pour être relancés.`}
        empty="Aucun minuteur"
        timers={board.mine}
        personal
        canAct={canAct}
        now={now}
      />
      <TimerList
        guildId={guildId}
        id="clan"
        title="Minuteurs du clan"
        description="Tout ce qui tourne en ce moment, le plus proche d’abord."
        empty="Aucun minuteur en cours"
        timers={board.clan}
        owners
        canAct={false}
        now={now}
        sheets={sheets}
      />
      <UpgradesSection
        key={JSON.stringify(board.upgrades)}
        guildId={guildId}
        upgrades={board.upgrades}
        canAct={canAct}
      />
      {board.canManage && <SettingsSection guildId={guildId} settings={board.settings} />}
    </>
  )
}
