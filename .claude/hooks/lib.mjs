// Outils communs aux hooks Claude Code du dépôt (Node, sans dépendance : Windows, macOS, Linux).

import { spawnSync } from 'node:child_process'
import path from 'node:path'

/** Racine du dépôt : fournie par Claude Code, sinon le dossier courant. */
export const root = process.env.CLAUDE_PROJECT_DIR ?? process.cwd()

/** Entrée JSON du hook (stdin) ; objet vide si absente ou illisible. */
export const readInput = async () => {
  let raw = ''
  for await (const chunk of process.stdin) raw += chunk
  try {
    return JSON.parse(raw)
  } catch {
    return {}
  }
}

/** Chemin relatif à la racine, séparateurs `/` (pour comparer sous Windows). */
export const relative = (file) => path.relative(root, path.resolve(root, file)).split(path.sep).join('/')

// `result.error` : le programme n'a pas pu être lancé (absent du PATH, délai dépassé).
const outcome = (result) => ({
  ok: result.status === 0,
  output: `${result.stdout ?? ''}${result.stderr ?? ''}${result.error ? `\n${result.error.message}` : ''}`.trim(),
})

/**
 * Lance une commande fixe par le shell (`npm`, `cargo` sont des .cmd/.exe sous Windows).
 * Jamais de nom de fichier ni d'autre valeur variable dans `command` : le shell
 * l'interpréterait (`$(…)`, `;`, `$guildId`). Pour un chemin : `exec`.
 */
export const run = (command, { cwd = root, timeout = 15 * 60_000 } = {}) =>
  outcome(spawnSync(command, { cwd, shell: true, encoding: 'utf8', timeout, maxBuffer: 64 * 1024 * 1024 }))

/** Lance un programme avec ses arguments, sans shell : un chemin de fichier y passe tel quel. */
export const exec = (file, args, { cwd = root, timeout = 15 * 60_000, trim = true } = {}) => {
  const result = spawnSync(file, args, { cwd, encoding: 'utf8', timeout, maxBuffer: 64 * 1024 * 1024 })
  return trim ? outcome(result) : { ok: result.status === 0, output: result.stdout ?? '' }
}

/** Dernières lignes d'une sortie, pour un retour lisible à l'agent. */
export const tail = (text, lines = 60) => text.split(/\r?\n/u).slice(-lines).join('\n')

/** Bloque l'action (code 2) : le message est renvoyé à l'agent. */
export const block = (message) => {
  process.stderr.write(`${message}\n`)
  process.exit(2)
}
