import { readData } from './api'

export async function fetchVersion(signal?: AbortSignal): Promise<string> {
  const data = await readData('/api/v1/version', { signal })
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
