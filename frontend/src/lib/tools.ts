import { safeLink } from './club'
import type { CatalogueModule } from './collection'
export type ToolModule = CatalogueModule
export type Card = {
  exempt: boolean
  id: string
  name: string
  category: string
  module_name: string
  summary: string
  fee: string
  requires_login: boolean
  tags: string[]
  featured_rank: number | null
}
export type Tool = Card & {
  module_enabled: boolean
  url: string
  scenario: string
  steps: string
  listed: boolean
  version: number
  checked_at: string
}
export type Proposal = {
  id: string
  name: string
  url: string
  experience: string
  state: 'pending' | 'returned' | 'approved' | 'exempt'
  reason: string | null
  version: number
  updated_at: string
  duplicate: boolean
  tool_id: string | null
}
export type Receipt = { id: string; name: string; created_at: string; outcome: string | null }
export type Issue = Omit<Receipt, 'outcome'> & {
  tool_id: string
  url: string
  problem: string
  version: number
  current_version: number
  current_url: string
  listed: boolean
}
export function publicUrl(raw: string) {
  const link = safeLink(raw.trim())
  if (!link) return ''
  const u = new URL(link)
  if (
    u.port ||
    /(?:\.|^)(?:internal|lan|home|localdomain|onion|intranet|invalid|arpa)$|\.$/i.test(
      u.hostname,
    ) ||
    [...u.searchParams.keys()].some((k) =>
      /^(?:access_token|token|password|passwd|secret|signature|api_key|apikey|sessionid|session|auth|qq|email)$/i.test(
        k,
      ),
    )
  )
    return ''
  return link
}
export function domain(raw: string) {
  const link = publicUrl(raw)
  return link ? new URL(link).hostname : ''
}
export function splitTags(raw: string) {
  return raw
    .split(/[,，、]/u)
    .map((x) => x.trim())
    .filter(Boolean)
}
export function toolQuery(
  q: string,
  category: string,
  page: number,
  modules: ReadonlyArray<Pick<ToolModule, 'code'>>,
) {
  const params = new URLSearchParams({ page: String(page), page_size: '9' })
  if (q.trim()) params.set('q', q.trim())
  if (modules.some((m) => m.code === category)) params.set('category', category)
  return ('/api/v1/tools?' + params) as `/api/v1/${string}`
}
