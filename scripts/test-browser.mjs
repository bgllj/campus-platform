import { spawnSync } from 'node:child_process'
import { randomUUID } from 'node:crypto'
import { loadEnvFile } from 'node:process'

const root = new URL('../', import.meta.url)
loadEnvFile(new URL('.env', root))
const name = 'ca_browser_' + randomUUID().replaceAll('-', '')
const port = Number(process.env.DB_PORT ?? '5433')
if (!Number.isInteger(port) || port < 1 || port > 65535 || !process.env.POSTGRES_PASSWORD) {
  throw new Error('Invalid local configuration')
}
const db = new URL('postgresql://campus@127.0.0.1/' + name)
db.port = String(port)
db.password = process.env.POSTGRES_PASSWORD
const env = {
  ...process.env, DATABASE_URL: db.href, QQ_AVATAR_ENABLED: 'false',
  API_BIND: '127.0.0.1:3100', PUBLIC_ORIGIN: 'http://127.0.0.1:5173',
}
function run(command, args, cwd = root) {
  const result = spawnSync(command, args, { cwd, env, stdio: 'inherit' })
  if (result.error) throw result.error
  if (result.status !== 0) throw new Error(command + ' failed')
}
const exec = ['compose', 'exec', '-T', 'db']
run('docker', [...exec, 'createdb', '-U', 'campus', name])
try {
  run('cargo', ['run', '--locked', '--manifest-path', 'backend/Cargo.toml', '--', 'migrate'])
  run(process.execPath, ['node_modules/@playwright/test/cli.js', 'test', ...process.argv.slice(2)],
    new URL('frontend/', root))
} finally {
  // Only remove the random database created successfully by this invocation.
  run('docker', [...exec, 'dropdb', '-U', 'campus', name])
}
