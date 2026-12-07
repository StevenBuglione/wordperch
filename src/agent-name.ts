export const DEFAULT_AGENT_NAME = 'Wordperch'
export const MAX_AGENT_NAME_LENGTH = 24
export type VoicePreference = {wake: boolean; pronounced: string; speak: boolean}

export function normalizeAgentName(value: unknown): string {
  if (typeof value !== 'string') return DEFAULT_AGENT_NAME
  const name = value.normalize('NFC').replace(/\s+/gu, ' ').trim()
  return name || DEFAULT_AGENT_NAME
}
