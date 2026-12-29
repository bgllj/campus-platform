export const topics = {
  recruitment: '违规招募',
  comment: '违规评论',
  message: '群消息举报',
  user: '用户违规',
  other: '其他异常',
}
export type Topic = keyof typeof topics
export type Ticket = {
  id: string
  version: number
  topic: Topic
  mine: boolean
  subject: string | null
  explanation: string | null
  excerpt: string | null
  current: boolean
  punishable: boolean
  overdue: boolean
  created_at: string
}
export type Penalty = {
  id: string
  case_id: string
  version: number
  subject: string
  kind: 'ban' | 'mute'
  reason: string
  created_at: string
  expires_at: string | null
}
export type LogEntry = {
  id: string
  actor: string
  action: string
  reason_code: string
  version: number
  created_at: string
}
export const actions: Record<string, string> = {
  'case.assign': '领取案件',
  'case.release': '交回案件',
  'case.review': '延期复核',
  'case.evidence': '查阅单条证据',
  'case.ban': '封禁账号',
  'case.mute': '账号禁言',
  'case.revoke': '解除处罚',
  'case.close': '结案',
  'case.remove': '处置内容并结案',
}
export const reasons: Record<string, string> = {
  CLAIM: '受理核查',
  HANDOFF: '转交处理',
  PENDING_VERIFICATION: '仍待核验',
  APPEAL_REVIEW: '申诉复核',
  VERIFY_VIOLATION: '核对违规事实',
  ASSESS_RISK: '评估安全风险',
  POLICY_VIOLATION: '违反社区规范',
  UNMUTE: '解除禁言',
  UNBAN: '解除封禁',
  RESOLVED: '已处理',
  DISMISSED: '未发现违规',
}
export const chatKinds: Record<string, string> = {
  fraud: '疑似诈骗',
  contact: '引导站外交流',
  abuse: '骚扰辱骂',
  other: '其他违规',
}
