import { readData } from './api'

export async function fetchVersion(): Promise<string> {
  const data = await readData('/api/v1/version')
  if (
    data &&
    typeof data === 'object' &&
    'version' in data &&
    typeof data.version === 'string' &&
    /^\d+\.\d+\.\d+$/.test(data.version)
  ) {
    return data.version
  }
  throw new Error('Invalid version response')
}
