import disks from '@/assets/disks.svg'
import toolbox from '@/assets/toolbox.svg'

export const directories = [
  { to: '/teams', title: '找队友', description: '找比赛、项目和学习搭档', art: disks },
  { to: '/tools', title: '找工具', description: '发现开发、学习与协作工具', art: toolbox },
] as const
