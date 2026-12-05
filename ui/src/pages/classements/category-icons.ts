// Icône de chaque catégorie de classement (et de sa distinction).

import type { LucideIcon } from 'lucide-react'
import { ClipboardCheck, Clock, Gamepad2, Link2, Shield, Zap } from 'lucide-react'

import type { StatsCategory } from '@/api/types'

export const CATEGORY_ICONS: Record<StatsCategory, LucideIcon> = {
  temps_de_jeu: Clock,
  assiduite: ClipboardCheck,
  defenses: Shield,
  reactivite: Zap,
  prison: Link2,
  temps_steam: Gamepad2,
}
