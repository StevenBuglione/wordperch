import { defineTheme } from '@astryxdesign/core/theme'
import { neutralTheme } from '@astryxdesign/theme-neutral/built'

/**
 * Wordperch Apple TV+ cinema theme transcribed directly from
 * docs/tv-redesign/pen/Wordperch-TV-v2.pen ($background #0C1015, $surface #192129,
 * $line #38424B, $title #F7F9FA, $muted #C0CCD1, $accent #A2E0D2, $paper #EEEAE0, $ink #152023).
 */
export const wordperchTheme = defineTheme({
  name: 'wordperch',
  extends: neutralTheme,
  typography: {
    heading: { family: '-apple-system', fallbacks: 'BlinkMacSystemFont, "SF Pro Display", "Segoe UI", Roboto, system-ui, sans-serif' },
    body: { family: '-apple-system', fallbacks: 'BlinkMacSystemFont, "SF Pro Text", "Segoe UI", Roboto, system-ui, sans-serif' },
  },
  radius: { base: 10, multiplier: 1.4 },
  tokens: {
    '--color-background-body': ['#f5f5f7', '#0C1015'],
    '--color-background-surface': ['#ffffff', '#121B20'],
    '--color-background-card': ['#ffffff', '#192129'],
    '--color-background-muted': ['#ececf0', '#151E26'],
    '--color-background-popover': ['#ffffff', '#192129'],
    '--color-text-primary': ['#152023', '#F7F9FA'],
    '--color-text-secondary': ['#4d5d66', '#C0CCD1'],
    '--color-border': ['#dce3e6', '#26313B'],
    '--color-border-emphasized': ['#c5d0d6', '#38424B'],
    '--color-border-control': ['#b6c4cc', '#38424B'],
    '--color-accent': ['#152023', '#F0F6F7'],
    '--color-on-accent': ['#ffffff', '#102026'],
    '--color-text-accent': ['#196b5e', '#A2E0D2'],
    '--color-icon-accent': ['#196b5e', '#A2E0D2'],
    '--color-accent-muted': ['#e2f3ef', '#1F3139'],
    '--text-display-1-size': 'clamp(2.75rem, 5.4vw, 5.25rem)',
    '--text-display-1-weight': '400',
    '--text-display-1-leading': '1.0',
    '--text-display-2-size': 'clamp(3.25rem, 8.2vw, 9rem)',
    '--text-display-2-weight': '700',
    '--text-display-2-leading': '1.05',
    '--text-display-3-size': 'clamp(1.75rem, 3.2vw, 3.1rem)',
    '--text-display-3-weight': '700',
    '--text-display-3-leading': '1.1',
    '--text-large-size': 'clamp(1.0625rem, 1.45vw, 1.45rem)',
    '--text-large-leading': '1.42',
    '--text-heading-1-size': 'clamp(1.25rem, 1.75vw, 1.75rem)',
    '--text-heading-2-size': 'clamp(1.125rem, 1.5vw, 1.5rem)',
  },
  components: {
    heading: {
      base: { letterSpacing: '-0.02em' },
      'type:display-1': { fontFamily: '"Instrument Serif", Georgia, serif', letterSpacing: '-0.015em' },
      'type:display-1+level:1': { fontFamily: '"Instrument Serif", Georgia, serif', fontWeight: '400' },
      'type:display-1+level:2': { fontFamily: '"Instrument Serif", Georgia, serif', fontWeight: '400' },
      'type:display-1+level:3': { fontFamily: '"Instrument Serif", Georgia, serif', fontWeight: '400' },
      'type:display-1+level:4': { fontFamily: '"Instrument Serif", Georgia, serif', fontWeight: '400' },
      'type:display-1+level:5': { fontFamily: '"Instrument Serif", Georgia, serif', fontWeight: '400' },
      'type:display-1+level:6': { fontFamily: '"Instrument Serif", Georgia, serif', fontWeight: '400' },
    },
    text: {
      'type:display-1': { fontFamily: '"Instrument Serif", Georgia, serif', letterSpacing: '-0.015em' },
      'type:display-2': { letterSpacing: '-0.03em' },
      'type:display-3': { letterSpacing: '0.16em', fontVariantNumeric: 'tabular-nums' },
      'type:label': { letterSpacing: '0.16em', textTransform: 'uppercase', fontWeight: '700' },
    },
    button: {
      base: {
        borderRadius: '9999px',
        fontWeight: '650',
        transitionProperty: 'transform, background-color, color, box-shadow',
        transitionDuration: '160ms',
        '--button-focus-offset': '4px',
        ':focus-visible': {
          backgroundColor: 'light-dark(#152023, #F0F6F7)',
          color: 'light-dark(#ffffff, #102026)',
          transform: 'scale(1.06)',
          boxShadow: '0 18px 40px rgba(0,0,0,0.55)',
        },
      },
      'variant:primary': { backgroundColor: 'light-dark(#152023, #F0F6F7)', color: 'light-dark(#ffffff, #102026)' },
      'variant:secondary': {
        backgroundColor: 'light-dark(rgba(21,32,35,0.08), rgba(25,33,41,0.9))',
        color: 'var(--color-text-primary)',
        borderColor: 'transparent',
        ':focus-visible': { backgroundColor: 'light-dark(#152023, #F0F6F7)', color: 'light-dark(#ffffff, #102026)' },
      },
      'variant:ghost': {
        color: 'var(--color-text-secondary)',
        ':focus-visible': { backgroundColor: 'light-dark(#152023, #F0F6F7)', color: 'light-dark(#ffffff, #102026)' },
      },
      'variant:destructive': {
        ':focus-visible': { backgroundColor: 'var(--color-error)', color: 'var(--color-on-error)' },
      },
    },
    'top-nav': {
      base: {
        backgroundColor: 'light-dark(rgba(245,245,247,0.9), rgba(12,16,21,0.92))',
        borderColor: 'var(--color-border)',
      },
    },
    section: {
      base: { borderRadius: '20px' },
    },
    card: {
      base: { borderRadius: '20px' },
    },
    'clickable-card': {
      base: {
        borderRadius: '14px',
        overflow: 'hidden',
        transitionProperty: 'transform, box-shadow',
        transitionDuration: '180ms',
        ':focus-visible': {
          transform: 'scale(1.05)',
          boxShadow: '0 22px 48px rgba(0,0,0,0.65)',
        },
      },
    },
    'progress-bar-fill': {
      'variant:accent': { backgroundColor: 'var(--color-text-accent)' },
    },
  },
})
