import { spawnSync } from 'node:child_process'
import { loadEnvFile } from 'node:process'

loadEnvFile(new URL('../.env', import.meta.url))
const result = spawnSync('cargo', ['run', '--locked', '--example', 'check_db'], {
  cwd: new URL('../backend/', import.meta.url),
  stdio: 'inherit',
})
if (result.error) throw result.error
process.exitCode = result.status ?? 1
