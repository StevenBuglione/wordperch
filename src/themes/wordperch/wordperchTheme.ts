import { defineTheme } from '@astryxdesign/core/theme'
import { neutralTheme } from '@astryxdesign/theme-neutral/built'

export const wordperchTheme = defineTheme({
  name: 'wordperch',
  extends: neutralTheme,
  tokens: {
    '--color-background-body': ['#f2f5fa', '#101b30'],
    '--color-background-surface': ['#fffefa', '#182640'],
    '--color-text-primary': ['#172a46', '#f4f0e8'],
    '--color-text-secondary': ['#485c77', '#aebcd1'],
    '--color-border-emphasized': ['#d2dcea', '#304765'],
    '--color-accent': ['#2457a6', '#a6c6ff'],
    '--color-on-accent': ['#ffffff', '#142542'],
    '--color-text-accent': ['#2457a6', '#a6c6ff'],
    '--color-icon-accent': ['#2457a6', '#a6c6ff'],
    '--color-accent-muted': ['#dbe8fa', '#2c496c'],
  },
})
