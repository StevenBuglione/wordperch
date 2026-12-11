import { defineTheme } from '@astryxdesign/core/theme'
import type { TokenName, TokenValue } from '@astryxdesign/core/theme'
import { neutralTheme } from '@astryxdesign/theme-neutral/built'

/**
 * WordPerch 2.0 for the web, from the design kit (design/kit/tokens.json): the same graphite as the
 * Compose apps in dark, and the Paper theme in light. Inter sets controls; Newsreader sets book
 * content (display headings, quotes and the reader). Gold (--color-position) marks the reading
 * position and nothing else. Focus is one white ring.
 */
const serif = '"Newsreader", Georgia, serif'

/** The kit's own tokens beside Astryx's: the reading-position gold, the nav glass and the book serif. */
const kitTokens = {
  '--color-text-tertiary': ['#6B655C', '#A1A1A6'],
  '--color-focus-ring': ['#1D1B18', '#F5F5F7'],
  '--color-position': ['#A86F12', '#F4C26B'],
  '--color-glass-nav': ['rgba(244,241,234,0.90)', 'rgba(28,28,30,0.70)'],
  '--color-shadow': ['rgba(29,27,24,0.20)', 'rgba(0,0,0,0.69)'],
  '--font-family-book': serif,
  // Reader page themes: each page colour and its ink, the same in light and dark, as the apps' Display sheet.
  '--color-page-graphite': ['#1F1F21', '#1F1F21'],
  '--color-ink-graphite': ['#D9D6D0', '#D9D6D0'],
  '--color-page-sepia': ['#F2E8D5', '#F2E8D5'],
  '--color-ink-sepia': ['#4B3A2A', '#4B3A2A'],
  '--color-page-paper': ['#FAF8F4', '#FAF8F4'],
  '--color-ink-paper': ['#1E1D1B', '#1E1D1B'],
} as Partial<Record<TokenName, TokenValue>>

export const wordperchTheme = defineTheme({
  name: 'wordperch',
  extends: neutralTheme,
  typography: {
    heading: { family: 'Inter', fallbacks: '-apple-system, BlinkMacSystemFont, "Segoe UI", system-ui, sans-serif' },
    body: { family: 'Inter', fallbacks: '-apple-system, BlinkMacSystemFont, "Segoe UI", system-ui, sans-serif' },
  },
  radius: { base: 10, multiplier: 1.4 },
  tokens: {
    ...kitTokens,
    '--color-background-body': ['#F4F1EA', '#0A0A0B'],
    '--color-background-surface': ['#EAE5DA', '#1C1C1E'],
    '--color-background-card': ['#EAE5DA', '#1C1C1E'],
    '--color-background-muted': ['rgba(29,27,24,0.06)', 'rgba(255,255,255,0.06)'],
    '--color-background-popover': ['rgba(251,249,244,0.97)', 'rgba(28,28,30,0.97)'],
    '--color-text-primary': ['#1D1B18', '#F5F5F7'],
    '--color-text-secondary': ['#3D3933', '#D1D1D6'],
    '--color-border': ['rgba(29,27,24,0.08)', 'rgba(255,255,255,0.08)'],
    '--color-border-emphasized': ['rgba(29,27,24,0.12)', 'rgba(255,255,255,0.12)'],
    '--color-border-control': ['rgba(29,27,24,0.12)', 'rgba(255,255,255,0.12)'],
    '--color-accent': ['#1D1B18', '#F5F5F7'],
    '--color-on-accent': ['#F4F1EA', '#0A0A0B'],
    '--color-text-accent': ['#1D1B18', '#F5F5F7'],
    '--color-icon-accent': ['#1D1B18', '#F5F5F7'],
    '--color-accent-muted': ['rgba(29,27,24,0.18)', 'rgba(255,255,255,0.18)'],
    '--color-error': ['#C9302C', '#FF453A'],
    '--text-display-1-size': '4.5rem',
    '--text-display-1-weight': '500',
    '--text-display-1-leading': '1.02',
    '--text-display-2-size': '3rem',
    '--text-display-2-weight': '500',
    '--text-display-2-leading': '1.05',
    '--text-display-3-size': '1.875rem',
    '--text-display-3-weight': '600',
    '--text-display-3-leading': '1.15',
    '--text-heading-1-size': '1.875rem',
    '--text-heading-1-weight': '600',
    '--text-heading-2-size': '1.25rem',
    '--text-heading-2-weight': '600',
    '--text-heading-3-size': '1.0625rem',
    '--text-heading-3-weight': '600',
    '--text-body-size': '0.9375rem',
    '--text-large-size': '1.0625rem',
    '--text-large-leading': '1.5',
  },
  components: {
    heading: {
      base: { letterSpacing: '-0.01em' },
      'type:display-1': { fontFamily: serif, letterSpacing: '-0.02em' },
      'type:display-2': { fontFamily: serif, letterSpacing: '-0.015em' },
      'type:display-1+level:1': { fontFamily: serif },
      'type:display-1+level:2': { fontFamily: serif },
      'type:display-1+level:3': { fontFamily: serif },
      'type:display-1+level:4': { fontFamily: serif },
      'type:display-1+level:5': { fontFamily: serif },
      'type:display-1+level:6': { fontFamily: serif },
      'type:display-2+level:1': { fontFamily: serif },
      'type:display-2+level:2': { fontFamily: serif },
      'type:display-2+level:3': { fontFamily: serif },
      'type:display-2+level:4': { fontFamily: serif },
      'type:display-2+level:5': { fontFamily: serif },
      'type:display-2+level:6': { fontFamily: serif },
    },
    text: {
      'type:display-1': { fontFamily: serif },
      'type:display-2': { fontFamily: serif },
      'type:label': { fontWeight: '600' },
    },
    button: {
      base: {
        borderRadius: '9999px',
        fontWeight: '600',
        transitionProperty: 'background-color, color, box-shadow',
        transitionDuration: '160ms',
      },
      'variant:primary': { backgroundColor: 'var(--color-accent)', color: 'var(--color-on-accent)' },
      'variant:secondary': {
        backgroundColor: 'light-dark(rgba(29,27,24,0.08), rgba(255,255,255,0.12))',
        color: 'var(--color-text-primary)',
        borderColor: 'transparent',
      },
      'variant:ghost': { color: 'var(--color-text-secondary)' },
    },
    'top-nav': {
      base: { backgroundColor: 'transparent', borderColor: 'transparent' },
    },
    section: { base: { borderRadius: '14px' } },
    card: { base: { borderRadius: '14px' } },
    'clickable-card': {
      base: { borderRadius: '6px', overflow: 'hidden', transitionProperty: 'box-shadow', transitionDuration: '160ms' },
    },
    'progress-bar-fill': {
      'variant:accent': { backgroundColor: 'var(--color-position)' },
    },
  },
})
