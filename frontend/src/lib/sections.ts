import team from '@/assets/team.svg'
import tool from '@/assets/tool.svg'

export const directories = [
  { to: '/teams', title: '找队友', description: '找比赛、项目和学习搭档', art: team },
  { to: '/tools', title: '找工具', description: '发现开发、学习与协作工具', art: tool },
] as const
