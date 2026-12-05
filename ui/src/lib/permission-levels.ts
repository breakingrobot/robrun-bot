import type { Level } from '@/api/types'

export const LEVELS: { value: Level; label: string; description: string }[] = [
  { value: 'membre', label: 'Soldats', description: 'Rôle Soldat (obligatoire pour tout le reste)' },
  { value: 'grade', label: 'Lieutenants', description: 'Rôle Lieutenant et au-dessus' },
  { value: 'lead', label: 'Leads', description: 'Rôle Lead et « Gérer le serveur »' },
  { value: 'admin', label: 'Administrateurs', description: '« Gérer le serveur » seulement' },
]

export const LEVEL_LABEL = Object.fromEntries(LEVELS.map((level) => [level.value, level.label])) as Record<
  Level,
  string
>

export const NO_ROLE = 'aucun'
