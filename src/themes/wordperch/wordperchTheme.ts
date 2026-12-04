import { defineTheme } from '@astryxdesign/core/theme'
import { neutralTheme } from '@astryxdesign/theme-neutral/built'

export const wordperchTheme = defineTheme({
  name: 'wordperch',
  extends: neutralTheme,
  tokens: {
    '--color-background-body': ['#edf3fc', '#0e192d'],
    '--color-background-surface': ['#ffffff', '#14233b'],
    '--color-text-primary': ['#102544', '#edf4ff'],
    '--color-text-secondary': ['#495e7c', '#a7bad6'],
    '--color-border-emphasized': ['#cdd9eb', '#314561'],
    '--color-accent': ['#2159b8', '#9cc6ff'],
    '--color-on-accent': ['#ffffff', '#102544'],
    '--color-text-accent': ['#2159b8', '#9cc6ff'],
    '--color-icon-accent': ['#2159b8', '#9cc6ff'],
    '--color-accent-muted': ['#c8dfff', '#355783'],
  },
})
