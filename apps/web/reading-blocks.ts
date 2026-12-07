import type { components } from './setup.generated'

type Descriptor = components['schemas']['BlockDescriptor']
type Manifest = components['schemas']['ReadingManifest']
type Book = components['schemas']['ReadingCopy']
type TextBlock = components['schemas']['TextBlock']
export type OpenSection = { href: string; length: number; blocks: Descriptor[] }

const sha256 = /^[0-9a-f]{64}$/

export function sectionIndex(book: Book, manifest: Manifest): OpenSection[] {
  if (book.editionId !== manifest.editionId || book.sourceSha256 !== manifest.sourceSha256 ||
      book.textVersion !== manifest.textVersion || !sha256.test(book.sourceSha256) ||
      manifest.blocks.length === 0 || manifest.blocks.length > 4096) {
    throw new Error('Manifest does not match this edition')
  }
  const sections: OpenSection[] = []
  for (const descriptor of manifest.blocks) {
    if (!sha256.test(descriptor.sha256) || !sha256.test(descriptor.id) ||
        !Number.isSafeInteger(descriptor.spineIndex) || !Number.isSafeInteger(descriptor.start) ||
        !Number.isSafeInteger(descriptor.end) || descriptor.end < descriptor.start ||
        descriptor.end - descriptor.start > 8192 || descriptor.spineIndex < 0 ||
        descriptor.spineIndex > sections.length) throw new Error('Invalid block descriptor')
    let section = sections[descriptor.spineIndex]
    if (!section) {
      section = {href: descriptor.href, length: 0, blocks: []}
      sections.push(section)
    }
    if (section.href !== descriptor.href || section.length !== descriptor.start ||
        section.blocks.some(previous => previous.id === descriptor.id)) throw new Error('Discontinuous manifest')
    section.blocks.push(descriptor)
    section.length = descriptor.end
  }
  return sections
}

export async function readSection(api: URL, edition: string, section: OpenSection, signal: AbortSignal): Promise<string> {
  const parts: string[] = []
  for (const descriptor of section.blocks) {
    const path = `editions/${encodeURIComponent(edition)}/blocks/${encodeURIComponent(descriptor.id)}`
    const response = await fetch(new URL(path, api), {signal})
    if (!response.ok) throw new Error('Block unavailable')
    const block: TextBlock = await response.json()
    const bytes = new Uint8Array(await crypto.subtle.digest('SHA-256', new TextEncoder().encode(block.text)))
    const digest = [...bytes].map(byte => byte.toString(16).padStart(2, '0')).join('')
    if (digest !== descriptor.sha256 || block.text.length !== descriptor.end - descriptor.start ||
        block.descriptor.id !== descriptor.id || block.descriptor.href !== descriptor.href) {
      throw new Error('Block did not match the manifest')
    }
    parts.push(block.text)
  }
  return parts.join('')
}
