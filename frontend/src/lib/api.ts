export class ApiFailure extends Error {
  readonly requestId?: string
  constructor(
    readonly status: number,
    requestId: string | null,
  ) {
    super('API unavailable')
    if (requestId && /^[0-9a-f]{8}-(?:[0-9a-f]{4}-){3}[0-9a-f]{12}$/i.test(requestId)) {
      this.requestId = requestId
    }
  }
}

export async function readData(path: `/api/v1/${string}`): Promise<unknown> {
  const response = await fetch(path, { signal: AbortSignal.timeout(5000), cache: 'no-store' })
  if (!response.ok) throw new ApiFailure(response.status, response.headers.get('X-Request-ID'))
  const envelope: unknown = await response.json()
  if (typeof envelope === 'object' && envelope && 'data' in envelope) return envelope.data
  return undefined
}
