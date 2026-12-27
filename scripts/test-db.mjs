import { spawnSync } from 'node:child_process'
import { loadEnvFile } from 'node:process'

loadEnvFile(new URL('../.env', import.meta.url))

// SQLx creates and removes disposable databases. Never inherit a deployment URL.
const port = Number(process.env.DB_PORT ?? '5433')
if (!Number.isInteger(port) || port < 1 || port > 65535 || !process.env.POSTGRES_PASSWORD) {
  throw new Error('Invalid development database configuration')
}
const url = new URL('postgresql://campus@127.0.0.1/postgres')
url.port = String(port)
url.password = process.env.POSTGRES_PASSWORD
const result = spawnSync(
  'cargo',
  ['test', '--locked', '--features', 'db-tests', '--lib', '--test', 'database'],
  {
    cwd: new URL('../backend/', import.meta.url),
    env: { ...process.env, DATABASE_URL: url.href },
    stdio: 'inherit',
  },
)
if (result.error) throw result.error
process.exitCode = result.status ?? 1
