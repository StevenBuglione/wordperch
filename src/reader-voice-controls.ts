import type { ReaderVoiceAction } from './reading-assistant'
import { HEADSET_MENU } from './events'

const small: Record<string,number> = {
  zero:0, one:1, two:2, three:3, four:4, five:5, six:6, seven:7, eight:8, nine:9, ten:10,
  eleven:11, twelve:12, thirteen:13, fourteen:14, fifteen:15, sixteen:16, seventeen:17, eighteen:18, nineteen:19,
  twenty:20, thirty:30, forty:40, fifty:50, sixty:60, seventy:70, eighty:80, ninety:90,
  first:1, second:2, third:3, fourth:4, fifth:5, sixth:6, seventh:7, eighth:8, ninth:9, tenth:10,
}
const digits = '\\d{1,4}'
const numberWord = '(?:' + Object.keys(small).join('|') + '|hundred|thousand)'
const spokenNumber = `(${digits}|${numberWord}(?:[ -](?:and[ -])?${numberWord}){0,5})\\b`
const chapterExpression = new RegExp(`(?:\\b(?:go (?:back )?to|jump (?:ahead )?to|skip to|(?:take|get|send|move) me (?:back )?to|bring me(?: (?:back )?to)?|put me (?:at|on|in)|open(?: up)?|start|read) (?:the )?|^)(?:chapter (?:number )?${spokenNumber}|${spokenNumber} chapter)`,'i')
const bookThenChapter = new RegExp(`^(?:open|start reading|switch to|read|resume) (.+?) (?:at|from|to) chapter ${spokenNumber}`,'i')
const speedExpression = new RegExp(`\\b(?:set|change|adjust|raise|lower|increase|decrease|slow|speed|make|read)(?: (?:the|my|it|reading|words?|per|minute|speed|rate|down|up|at|to)){0,8} to ${spokenNumber}|\\bread at ${spokenNumber}|\\b${spokenNumber} (?:wpm|words per minute)\\b`,'i')
const sizeExpression = new RegExp(`\\b(?:set|change|make) (?:the )?(?:text|font)(?: size)? (?:to )?${spokenNumber}`,'i')
const follows = /(?:,?\s+(?:and then|and|then)\s+)(?=(?:go|jump|skip|take|bring|open|start|set|change|adjust|make|read|play|resume|pause|stop|show|review|quiz|browse|download)\b)/i
const trailingPace = new RegExp(`\\s+at ${spokenNumber}\\s+(?:wpm|words per minute)\\b.*$`,'i')
const seekPercent = new RegExp(`\\b(?:go|jump|skip|seek|move) (?:to )?${spokenNumber}\\s*(?:percent\\b|%)`,'i')
const seekPage = new RegExp(`\\b(?:go to|jump to|open|skip to) page ${spokenNumber}`,'i')
const scrollExpression = new RegExp(`^(?:scroll|move|roll) (up|down)(?: (?:by )?${spokenNumber})?`,'i')

function bookTitle(value: string) {
  return value.split(follows,1)[0].replace(trailingPace,'').trim().replace(/^(?:the book|the ebook)\s+/i,'').replace(/[.?!,]+$/,'').trim()
}

function spokenInteger(value: string) {
  if (/^\d+$/.test(value)) return Number(value)
  const words = value.toLowerCase().split(/[ -]+/)
  if ((words.length === 2 || words.length === 3 && small[words[2]] > 0 && small[words[2]] < 10) &&
      small[words[0]] > 0 && small[words[0]] < 10 && small[words[1]] >= 20 && small[words[1]] < 100)
    return small[words[0]] * 100 + small[words[1]] + (small[words[2]] ?? 0)
  let total = 0
  let part = 0
  for (const word of words) {
    if (word === 'hundred') part = (part || 1) * 100
    else if (word === 'thousand') {total += (part || 1) * 1000;part = 0}
    else if (word in small) part += small[word]
  }
  return total + part
}

export function chapterNumber(title: string) {
  const match = title.match(new RegExp(`^chapter\\s+${spokenNumber}`,'i'))
  return match ? spokenInteger(match[1]) : undefined
}

export type ChapterReference = {chapter:string;book?:string}
const spokenChapter = new RegExp(`\\bchapter (?:number )?${spokenNumber}|\\b${spokenNumber} chapter\\b`, 'gi')

export function chapterReferences(text:string):ChapterReference[] {
  const references:ChapterReference[] = []
  for (const match of text.matchAll(spokenChapter)) {
    const chapter = String(spokenInteger(match[1] || match[2]))
    const tail = text.slice(match.index + match[0].length)
    const title = tail.match(/^\s*,?\s*(?:of|in|from)\s+(.+?)(?=,?\s+(?:and (?:chapter|what|then)|without|for me|please)\b|[?!]|$)/i)?.[1].trim()
    const book = title && !/^(?:(?:this|that|the|my)(?: current)?|current) (?:book|chapter|novel)[.!]?$/i.test(title) ? bookTitle(title) : undefined
    if (!references.some(item=>item.chapter===chapter && item.book===book)) references.push({chapter,book})
  }
  if (!references.length && /\b(?:the )?(?:previous|last) chapter\b/i.test(text)) references.push({chapter:'previous'})
  if (!references.length && /\b(?:this|current) chapter\b/i.test(text)) references.push({chapter:'current'})
  return references
}

export function directReaderCommands(utterance: string): ReaderVoiceAction[] {
  const text = utterance.trim().replace(/’/g,"'").replace(/^[,.;!?\s]+/,'')
    .replace(/^(?:(?:okay|ok|cool|yeah|yep|well|um|uh|please|let(?:'?s| us)?(?=[, ]+(?:open|go|find|read|set|switch|start)\b)|could you|can you|would you|will you|now)[,.!\s]+)+/i,'')
    .replace(/\b([1-9]00),? and (\d{1,2})\b/g,(_match,hundreds,tens) => String(Number(hundreds) + Number(tens)))
  if (/^(?:what(?:'s| is) (?:on (?:the |this )?screen|selected|the question)|what (?:can (?:i|you) (?:choose|do)|are my options)|is that all you can do|read (?:the screen|the question|the options))\b/i.test(text))
    return [{action:'headset-where',value:''}]
  if (/^(?:what(?:'s| is) (?:my |the |our )?(?:current )?(?:reading (?:speed|pace)|speed|pace|wpm|words per minute)|how (?:fast|quickly) (?:am i reading|are we reading|is it going))\b/i.test(text))
    return [{action:'speed',value:'current'}]
  if (/^(?:go back|back up|previous screen|close (?:this|the) menu|back)[.?!]*$/i.test(text)) return [{action:'headset-back',value:''}]
  if (/^(?:close|exit|quit) wordperch[.?!]*$/i.test(text)) return [{action:'headset-menu',value:'exit'}]
  const dictated = text.match(/^(?:take|make|draft|write|save|dictate) (?:a |this |my )?note(?: that\b| saying\b|[:,]\s*|\s+[–—-]\s+)(.+)$/i)
  if (dictated?.[1].trim()) return [{action:'draft-note',value:dictated[1].trim()}]
  const scroll = text.match(scrollExpression)
  if (scroll) return [{action:'headset-scroll',value:String((scroll[1].toLowerCase() === 'up' ? -1 : 1) * (scroll[2] ? spokenInteger(scroll[2]) : 1))}]
  const selection = text.match(/^(?:tap(?: on)?|pick|choose|select|answer|click(?: on)?)\b\s*(.*?)[.?!]*$/i)
  if (selection) return [{action:'headset-select',value:selection[1]}]
  const difficulty = text.match(/^(?:set|change) (?:the )?(?:quiz )?difficulty (?:to )?(easy|standard|hard)[.?!]*$/i)
  if (difficulty) return [{action:'quiz-setup',value:''},{action:'headset-select',value:'Difficulty'},{action:'headset-select',value:difficulty[1]}]
  if (/^start (?:a |the )?(?:chapter )?quiz[.?!]*$/i.test(text))
    return [{action:'quiz-setup',value:''},{action:'headset-select',value:'Quiz with'}]
  if (/^(?:dictate (?:a|a new|my) note|start dictation)[.?!]*$/i.test(text)) return [{action:'headset-menu',value:'take-note'}]
  if (/^(?:open|start) voice search[.?!]*$/i.test(text)) return [{action:'headset-menu',value:'voice-search'}]
  if (/^(?:cancel|stop) (?:this |the )?download[.?!]*$/i.test(text)) return [{action:'headset-select',value:'Cancel download'}]
  if (/^(?:retry|resume) (?:this |the )?download[.?!]*$/i.test(text)) return [{action:'headset-select',value:'Retry download'}]
  const menuName = text.match(/^(?:open(?: up)?|show(?: me)?|go (?:into|to)|take me to)(?: the)? (.+?)(?: menu| screen)?[.?!]*$/i)?.[1].toLowerCase()
  const menu = HEADSET_MENU.find(item => item.label.toLowerCase() === menuName && item.action !== 'assistant')
  if (menu) {
    const common = {library:'library',chapters:'contents',notebook:'notebook',quiz:'quiz-setup',browse:'browse-words'}
    const action = common[menu.action as keyof typeof common]
    return [action ? {action,value:''} : {action:'headset-menu',value:menu.action}]
  }
  if (/^(?:what|why|who|when|where|how)\b/i.test(text) && !/^(?:what(?:'s| is) my progress|how far|how much)/i.test(text)) return []
  const found: (ReaderVoiceAction & {at:number})[] = []
  const add = (action:string, match:RegExpMatchArray | null, value='') => {
    if (match) found.push({action,value,at:match.index ?? 0})
  }
  const chapter = text.match(chapterExpression)
  if (chapter) {
    const after = text.slice((chapter.index ?? 0) + chapter[0].length)
    const scope = after.match(/^[\s,]+(?:of|in|on|from)\s+(.+)/i)
    const title = scope ? bookTitle(scope[1]) : ''
    if (title && !/^(?:(?:this|the|my)(?: current)?|current) (?:book|chapter)$/i.test(title))
      found.push({action:'open-book',value:title,at:(chapter.index ?? 0) - .5})
    add('go-to-chapter',chapter,String(spokenInteger(chapter[1] || chapter[2])))
  } else {
    const bookChapter = text.match(bookThenChapter)
    if (bookChapter) {
      add('open-book',bookChapter,bookTitle(bookChapter[1]))
      add('go-to-chapter',bookChapter,String(spokenInteger(bookChapter[2])))
    }
  }
  const page = text.match(seekPage)
  if (page) add('go-to-page',page,String(spokenInteger(page[1])))
  const percent = text.match(seekPercent)
  if (percent) add('seek-percent',percent,String(spokenInteger(percent[1])))
  add('book-start',text.match(/\b(?:go to|return to|jump to) (?:the )?(?:start|beginning) of (?:this |the )?book\b/i))
  add('refresh-library',text.match(/^(?:refresh|sync|reload) (?:my |the )?(?:library|bookshelf)\b/i))
  const size = text.match(sizeExpression)
  add('text-size',text.match(/\b(?:use|switch to|select|set(?: the)? font to) (?:the )?(?:default|system|built[- ]in|firmware)(?: system)? font\b/i),'system')
  if (size) add('text-size',size,String(spokenInteger(size[1])))
  else {
    add('text-size',text.match(/\b(?:make|set|change) (?:the )?(?:words|text|font) (?:a little )?(?:bigger|larger)\b/i),'larger')
    add('text-size',text.match(/\b(?:make|set|change) (?:the )?(?:words|text|font) (?:a little )?smaller\b/i),'smaller')
  }
  const speed = text.match(speedExpression)
  if (speed && (!size || speed.index !== size.index)) {
    const capture = speed.slice(1).find(Boolean)
    if (capture) add('speed',speed,String(spokenInteger(capture)))
  } else if (!speed) {
    add('speed',text.match(/^(?:read |go )?(?:slower|slow down)(?: a (?:little|bit))?\b/i),'-25')
    add('speed',text.match(/^(?:read |go )?(?:faster|speed up)(?: a (?:little|bit))?\b/i),'+25')
  }
  const facet = text.match(/\b(?:browse|show|open|list|sort) (?:my |the )?(?:(?:library|bookshelf|books) )?by (title|author|genre)\b/i)
  const subset = text.match(/\b(?:browse|show|open|list) (?:my |the )?(downloaded|recently read|recent) books\b/i)
  const librarySection = text.match(/^(?:(?:go (?:to|into)|open(?: up)?|show(?: me)?|choose|select|switch to|(?:take|bring) me to) )?(?:my |the )?(?:book )?(authors|titles|genres|downloads|recently read)\b/i)
  if (facet) add('library-view',facet,facet[1].toLowerCase())
  else if (subset) add('library-view',subset,subset[1].toLowerCase() === 'downloaded' ? 'downloaded' : 'recent')
  else if (librarySection) {
    const section = librarySection[1].toLowerCase()
    add('library-view',librarySection,section === 'downloads' ? 'downloaded' : section === 'recently read' ? 'recent' : section.slice(0,-1))
  }
  else add('library',text.match(/\b(?:show|open|go to|take me to|back to|browse) (?:my |the )?(?:library|bookshelf)\b/i))
  add('resume-book',text.match(/^(?:open|resume|continue|pick up) (?:my |the )?(?:last|previous|current) book\b/i))
  add('next-chapter',text.match(/^(?:(?:go to|jump to|skip to|start|open|read) )?(?:the )?next chapter\b/i))
  add('previous-chapter',text.match(/^(?:(?:go (?:back )?to|jump to|open|read) )?(?:the )?previous chapter\b/i))
  add('contents',text.match(/\b(?:show|open|list) (?:the )?(?:contents|chapters|chapter list)\b/i))
  add('quiz-setup',text.match(/^(?:(?:open(?: up)?|show(?: me)?|go (?:to|into)|take me to|in|into) )?(?:the |my )?(?:chapter )?quiz(?:zes)?(?: (?:section|menu|options))?(?: in (?:the |my )?(?:app|reader|glasses))?(?=\s*(?:[.?!]|$)|\s+and\b)/i))
  add('browse-words',text.match(/^(?:browse words|show (?:the )?(?:surrounding words|passage)|(?:switch|go) to (?:regular|normal|standard) reading)\b/i))
  add('notebook',text.match(/\b(?:show|open|browse) (?:my |the )?(?:notebook|notes)\b/i))
  add('write-note',text.match(/^(?:start|take|make|write) (?:a |new |a new )?note[.?!]*$/i))
  add('progress',text.match(/^(?:what(?:'s| is) my progress|how far (?:am I|have I read)|how much (?:time )?(?:is )?(?:left|remaining))\b/i))
  if (/^(?:turn off (?:the )?(?:chapter pause|stop at chapters)|don['’]t (?:pause|stop) at (?:the )?end of (?:each |a )?chapters?)\b/i.test(text))
    add('chapter-pause',text.match(/^./),'off')
  else add('chapter-pause',text.match(/^(?:(?:enable|turn on) (?:the )?chapter pause|(?:pause|stop) at (?:the )?end of (?:each |a )?chapters?)\b/i),'on')
  add('rewind',text.match(/^(?:go back|rewind|repeat|read) (?:the )?(?:last|previous|one|a) sentence\b/i))
  add('advance',text.match(/^(?:go to |read |skip to )?(?:the )?next sentence\b/i))
  add('pause',text.match(/(?:^|\b(?:and|then)\s+)(?:pause|stop)(?: (?:reading|playback|the book))?[.?!]*$/i))
  add('play',text.match(/(?:^|\b(?:and|then)\s+)(?:play|resume|start reading|keep reading|continue reading)[.?!]*$/i))
  const open = text.match(/^(?:open|download|start reading|switch to|pick up) (?!my |chapter\b|page\b)(.+)/i)
  if (open && !found.some(item => ['open-book','library','library-view','resume-book','contents','go-to-page','browse-words','notebook','write-note',
    'next-chapter','previous-chapter','quiz-setup'].includes(item.action))) {
    const title = bookTitle(open[1])
    if (title) add('open-book',open,title)
  }
  if (!found.length) {
    const search = text.match(/^(?:find|search for|look for|look up) (.+?)[.?!]*$/i)
    if (search) add('search-books',search,search[1])
  }
  return found.sort((a,b)=>a.at-b.at).slice(0,8).map(({action,value})=>({action,value}))
}

export function soundsLikeDiscussion(text: string) {
  return /\b(?:what|why|who|when|where|how) (?:did|does|was|were|is|are|could|do|would|had|happened|can I understand)\b|\b(?:explain|compare|contrast|timeline|define|unpack|walk me through|what happens|what happened|how many|how much|discuss|talk (?:it through|about|with)|quiz|review|recap|summarize|summary|meaning)\b/i.test(text)
}
