// PostToolUse (Edit, Write, MultiEdit) : formate le fichier modifié. Une erreur (syntaxe cassée)
// est renvoyée tout de suite à l'agent plutôt qu'à la fin.

import { existsSync } from 'node:fs'
import path from 'node:path'

import { block, exec, readInput, relative, root, tail } from './lib.mjs'

const input = await readInput()
const file = input.tool_input?.file_path
if (!file || !existsSync(file)) process.exit(0)
const rel = relative(file)

if (rel.endsWith('.rs')) {
  // rustfmt lit rustfmt.toml (édition, largeur) depuis la racine du dépôt.
  const result = exec('rustfmt', ['--edition', '2024', '--', rel])
  if (!result.ok) block(`rustfmt a échoué sur ${rel} :\n${tail(result.output, 30)}`)
} else if (rel.startsWith('ui/') && /\.(?:ts|tsx|js|mjs|css|json)$/u.test(rel) && !rel.includes('/generated/')) {
  // Lancé par Node, sans `npx` (un .cmd sous Windows, donc un shell) : le chemin reste un argument.
  const oxfmt = path.join(root, 'ui', 'node_modules', 'oxfmt', 'bin', 'oxfmt')
  if (!existsSync(oxfmt)) process.exit(0)
  const result = exec(process.execPath, [oxfmt, '--', rel.slice('ui/'.length)], { cwd: path.join(root, 'ui') })
  if (!result.ok) block(`oxfmt a échoué sur ${rel} :\n${tail(result.output, 30)}`)
}
