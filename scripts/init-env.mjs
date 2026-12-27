import { randomBytes } from 'node:crypto'
import { readFileSync, writeFileSync } from 'node:fs'

const template = readFileSync(new URL('../.env.example', import.meta.url), 'utf8')
const env = template.replace(/^POSTGRES_PASSWORD=$/m, 'POSTGRES_PASSWORD=' + randomBytes(24).toString('hex'))
try {
  writeFileSync(new URL('../.env', import.meta.url), env, { flag: 'wx', mode: 0o600 })
  console.log('Created local .env')
} catch (error) {
  if (error.code !== 'EEXIST') throw error
  console.log('Using existing .env unchanged')
}
