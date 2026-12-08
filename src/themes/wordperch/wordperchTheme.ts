import { defineTheme } from '@astryxdesign/core/theme'
import { neutralTheme } from '@astryxdesign/theme-neutral/built'

/**
 * Wordperch "cinema" theme: an Apple TV–style obsidian canvas, warm-white pill
 * controls, editorial serif display titles and couch-distance display type.
 * Light values are kept for completeness; the reader and TV render dark.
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
    '--color-background-body': ['#f5f5f7', '#0b0c0e'],
    '--color-background-surface': ['#ffffff', '#121317'],
    '--color-background-card': ['#ffffff', '#1a1b20'],
    '--color-background-muted': ['#ececf0', '#17181c'],
    '--color-background-popover': ['#ffffff', '#1f2025'],
    '--color-text-primary': ['#1d1d1f', '#f5f5f7'],
    '--color-text-secondary': ['#5f5f66', '#a1a1a8'],
    '--color-border': ['#e2e2e7', '#25262b'],
    '--color-border-emphasized': ['#d2d2d8', '#34353b'],
    '--color-border-control': ['#c7c7cd', '#3d3e44'],
    '--color-accent': ['#1d1d1f', '#f5f5f7'],
    '--color-on-accent': ['#ffffff', '#111214'],
    '--color-text-accent': ['#8a6a3b', '#dfcaab'],
    '--color-icon-accent': ['#8a6a3b', '#dfcaab'],
    '--color-accent-muted': ['#e8e8ed', '#2a2b31'],
    '--text-display-1-size': 'clamp(2.75rem, 5.5vw, 5.5rem)',
    '--text-display-1-weight': '400',
    '--text-display-1-leading': '1.02',
    '--text-display-2-size': 'clamp(3.25rem, 8.5vw, 9.5rem)',
    '--text-display-2-weight': '600',
    '--text-display-2-leading': '1.05',
    '--text-display-3-size': 'clamp(1.75rem, 3.2vw, 3.25rem)',
    '--text-display-3-weight': '600',
    '--text-display-3-leading': '1.1',
    '--text-large-size': 'clamp(1.0625rem, 1.45vw, 1.5rem)',
    '--text-large-leading': '1.45',
    '--text-heading-1-size': 'clamp(1.25rem, 1.8vw, 1.85rem)',
    '--text-heading-2-size': 'clamp(1.125rem, 1.5vw, 1.625rem)',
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
      'type:display-2': { letterSpacing: '-0.035em' },
      'type:display-3': { letterSpacing: '0.16em', fontVariantNumeric: 'tabular-nums' },
      'type:label': { letterSpacing: '0.16em', textTransform: 'uppercase', fontWeight: '650' },
    },
    button: {
      base: {
        borderRadius: '9999px',
        fontWeight: '600',
        transitionProperty: 'transform, background-color, color, box-shadow',
        transitionDuration: '160ms',
        '--button-focus-offset': '4px',
        ':focus-visible': {
          backgroundColor: 'light-dark(#1d1d1f, #f5f5f7)',
          color: 'light-dark(#ffffff, #111214)',
          transform: 'scale(1.06)',
          boxShadow: '0 18px 40px rgba(0,0,0,0.45)',
        },
      },
      'variant:primary': { backgroundColor: 'light-dark(#1d1d1f, #f5f5f7)', color: 'light-dark(#ffffff, #111214)' },
      'variant:secondary': {
        backgroundColor: 'light-dark(rgba(0,0,0,0.06), rgba(255,255,255,0.12))',
        color: 'var(--color-text-primary)',
        borderColor: 'transparent',
        ':focus-visible': { backgroundColor: 'light-dark(#1d1d1f, #f5f5f7)', color: 'light-dark(#ffffff, #111214)' },
      },
      'variant:ghost': {
        color: 'var(--color-text-secondary)',
        ':focus-visible': { backgroundColor: 'light-dark(#1d1d1f, #f5f5f7)', color: 'light-dark(#ffffff, #111214)' },
      },
      'variant:destructive': {
        ':focus-visible': { backgroundColor: 'var(--color-error)', color: 'var(--color-on-error)' },
      },
    },
    'top-nav': {
      base: {
        backgroundColor: 'light-dark(rgba(245,245,247,0.9), rgba(11,12,14,0.92))',
        borderColor: 'var(--color-border)',
      },
    },
    section: {
      base: { borderRadius: '24px' },
    },
    card: {
      base: { borderRadius: '24px' },
    },
    'progress-bar-fill': {
      'variant:accent': { backgroundColor: 'var(--color-text-accent)' },
    },
  },
})
