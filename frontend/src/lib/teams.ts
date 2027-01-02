export { useList, useWrite as useTeamWrite, operationError as teamError } from './collection'
export type TeamModule = {
  code: string
  name: string
  description: string
  enabled: boolean
  position: number
  version: number
}
export const modes = { taxi: '一起打车', car: '有车同行' }
export type Ride = {
  mode: keyof typeof modes
  origin: string
  destination: string
  cost: number | null
}
export type Category = string
export const states = {
  open: '招募中',
  full: '已满员',
  closed: '已主动关闭',
  expired: '已截止',
  removed: '已下架',
  paused: '暂停招募',
  dissolved: '已解散',
}
export const reviews = { pending: '待审核', approved: '审核通过', removed: '已下架' }
export const decision = {
  pending: '待审批',
  approved: '已通过',
  rejected: '未通过',
  expired: '已过期',
  withdrawn: '已撤回',
  cancelled: '招募已停止',
}
export type Draft = {
  title: string
  category: Category
  skills: string
  tasks: string
  schedule: string
  capacity: number
  deadline: string
  version?: number
}
export type Team = Draft & {
  ride: Ride | null
  module_name: string
  module_enabled: boolean
  id: string
  captain: string
  captain_public: string
  avatar_path: string | null
  creator: string
  member_count: number
  vacancies: number
  version: number
  revision: number
  state: keyof typeof states
  review: keyof typeof reviews
  member: boolean
  pending: boolean
  closed: boolean
  removed: boolean
  expired: boolean
  removal_reason: string | null
  updated_at: string
  published_at: string
}
export type Member = {
  id: string
  nickname: string
  user_public: string
  captain: boolean
  joined_at: string
  muted_until: string | null
}
export type Application = {
  carpool: boolean
  id: string
  team_id: string
  title: string
  version: number
  nickname: string
  intro: string
  skills: string
  reason: string
  created_at: string
  state: keyof typeof decision
}
export type Post = {
  id: string
  root_id: string | null
  body: string | null
  nickname: string | null
  replying_to: string | null
  mine: boolean
  pinned: boolean
  likes: number
  liked: boolean
  replies: number
  created_at: string
}
export type Notice = {
  id: string
  team_id: string
  title: string
  kind: string
  seen: boolean
  created_at: string
}

export const warning = '请在站内交流。不要留下联系方式或链接，切勿转账或支付押金。'
export function risky(text: string) {
  return /https?|www|@|\.(com|cn|net|org|io|cc|xyz|site|top)\b|q[\W_]*q|微[\W_]*信|加[微v群]|群号|押金|转账|扫码|二维码|保证金|先付|(?:\d[\s._-]*){5}/i.test(
    text.normalize('NFKC').replace(/[\s\u200b]/g, ''),
  )
}
