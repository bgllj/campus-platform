export class ApiFailure extends Error {
  readonly requestId?: string
  constructor(
    readonly status: number,
    requestId: string | null = null,
    readonly code?: string,
  ) {
    super('API unavailable')
    if (requestId && /^[0-9a-f]{8}-(?:[0-9a-f]{4}-){3}[0-9a-f]{12}$/i.test(requestId))
      this.requestId = requestId
  }
}

type RequestOptions = { signal?: AbortSignal; withMeta?: boolean } & (
  | { method?: 'GET' }
  | {
      method: 'POST' | 'PATCH' | 'PUT' | 'DELETE'
      body: object
      csrf?: string
      key?: string
      csv?: boolean
    }
)

// Only accept same-origin, versioned endpoints. Never forward a write on redirect.
export async function readData(
  path: `/api/v1/${string}`,
  options: RequestOptions = {},
): Promise<unknown> {
  const url = new URL(path, 'https://local.invalid')
  if (!path.startsWith('/api/v1/') || !url.pathname.startsWith('/api/v1/') || url.hash)
    throw new ApiFailure(400)
  const csv = 'csv' in options && options.csv
  const timeout = AbortSignal.timeout(csv ? 120000 : path.includes('/health/') ? 5000 : 15000)
  const signal = options.signal ? AbortSignal.any([options.signal, timeout]) : timeout
  try {
    const response = await fetch(path, {
      signal,
      cache: 'no-store',
      credentials: 'same-origin',
      redirect: 'error',
      ...('body' in options && {
        method: options.method,
        headers: {
          'Content-Type': 'application/json',
          ...(options.key && { 'Idempotency-Key': options.key }),
          ...(options.csrf && { 'X-CSRF-Token': options.csrf }),
        },
        body: JSON.stringify(options.body),
      }),
    })
    const id = response.headers.get('X-Request-ID')
    if (!response.ok) {
      const detail = await response.json().catch(() => null)
      throw new ApiFailure(
        response.status,
        id,
        typeof detail?.error?.code === 'string' ? detail.error.code : undefined,
      )
    }
    if (csv) {
      if (!response.headers.get('content-type')?.startsWith('text/csv'))
        throw new ApiFailure(502, id)
      return await response.blob()
    }
    if (response.status === 204) return
    const text = await response.text()
    if (!text && [201, 202].includes(response.status)) return
    let value: unknown
    try {
      value = JSON.parse(text)
    } catch {
      throw new ApiFailure(502, id)
    }
    if (value && typeof value === 'object' && 'data' in value)
      return options.withMeta ? value : value.data
    return undefined
  } catch (error) {
    if (signal.aborted) throw signal.reason
    if (error instanceof ApiFailure) throw error
    throw new ApiFailure(0)
  }
}

export function explain(error: unknown, action?: string) {
  if (error instanceof DOMException && error.name === 'TimeoutError')
    return '请求超时，请稍后重试。'
  if (error instanceof ApiFailure && error.status) {
    const id = error.requestId ? '（请求编号 ' + error.requestId + '）' : ''
    switch (error.status) {
      case 429:
        return '操作过于频繁，请稍后再试。'
      case 401:
        return action === 'login'
          ? '邮箱或密码不正确，或账号暂不可用。'
          : '登录已失效，请重新登录。'
      case 403:
        return '没有操作权限或安全验证已失效，请刷新后重试。'
      case 404:
        return '内容不存在或已下架。'
      case 409:
        return '内容已更新，请重新加载后再试。'
      case 422:
        if (action === 'code') return '请使用数字 QQ 邮箱。'
        if (action === 'me') return '请检查昵称格式。'
        if (action === 'register' || action === 'reset')
          return '验证码无效或已过期，请核对邮箱和验证码。'
        return '请检查填写的内容。'
      default:
        return '服务暂不可用，请稍后重试。' + id
    }
  }
  return '无法连接服务，请检查网络后重试。'
}
