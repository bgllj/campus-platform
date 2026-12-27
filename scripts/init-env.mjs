import { randomBytes } from 'node:crypto'
import { appendFileSync, readFileSync, writeFileSync } from 'node:fs'

const template = readFileSync(new URL('../.env.example', import.meta.url), 'utf8')
const secret = randomBytes(32).toString('hex')
const env = template.replace(/^AUTH_SECRET=$/m, 'AUTH_SECRET=' + secret).replace(/^POSTGRES_PASSWORD=$/m, 'POSTGRES_PASSWORD=' + randomBytes(24).toString('hex'))
try {
  writeFileSync(new URL('../.env', import.meta.url), env, { flag: 'wx', mode: 0o600 })
  console.log('Created local .env')
} catch (error) {
  if (error.code !== 'EEXIST') throw error
  const file = new URL('../.env', import.meta.url)
  if (!/^\s*AUTH_SECRET\s*=/m.test(readFileSync(file, 'utf8'))) {
    appendFileSync(file, '\nAUTH_SECRET=' + secret + '\n')
    console.log('Added missing development AUTH_SECRET')
  } else {
    console.log('Using existing .env unchanged')
  }
}
