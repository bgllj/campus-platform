export async function fetchVersion(): Promise<string> {
  const response = await fetch('/api/v1/version', {
    signal: AbortSignal.timeout(5000),
    cache: 'no-store',
  })
  if (!response.ok) throw new Error('API unavailable')
  const body: unknown = await response.json()
  if (
    typeof body === 'object' &&
    body &&
    'data' in body &&
    typeof body.data === 'object' &&
    body.data &&
    'version' in body.data
  ) {
    const version = body.data.version
    if (typeof version === 'string' && /^\d+\.\d+\.\d+$/.test(version)) return version
  }
  throw new Error('Invalid version response')
}
