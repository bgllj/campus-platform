import type { VariantProps } from 'class-variance-authority'
import { cva } from 'class-variance-authority'
export { default as Button } from './Button.vue'

export const buttonVariants = cva(
  'inline-flex min-h-11 items-center justify-center gap-2 rounded-lg font-semibold transition-colors cursor-pointer disabled:cursor-default disabled:opacity-55 [&_svg]:pointer-events-none [&_svg]:size-5 [&_svg]:shrink-0',
  {
    variants: {
      variant: {
        default: 'bg-primary text-primary-foreground hover:bg-[#ff6927]',
        destructive: 'bg-destructive text-white hover:bg-[#932014]',
        outline: 'border border-input bg-white hover:bg-accent',
        secondary: 'bg-ink text-white hover:bg-[#394840]',
        ghost: 'hover:bg-accent',
        link: 'text-action underline-offset-4 hover:underline',
      },
      size: {
        default: 'px-5 py-2 text-base',
        sm: 'px-4 py-2 text-sm',
        lg: 'min-h-13 px-7 text-[17px]',
        icon: 'size-11',
      },
    },
    defaultVariants: { variant: 'default', size: 'default' },
  },
)
export type ButtonVariants = VariantProps<typeof buttonVariants>
