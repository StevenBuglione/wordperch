import '../app/destination.dart';

/// Each value links a review entry, a reference filename stem and a manual task.
const stops = <Destination, (String, String, String)>{
  Destination.libraryPage: (
    'Library',
    'library',
    'Choose a title or change the shelf and sort order.',
  ),
  Destination.find: (
    'Search',
    'find',
    'Try "nroth line" or "a lighthouse last winter".',
  ),
  Destination.author: (
    'Author',
    'author',
    'Browse 58 books, search within them or open a series.',
  ),
  Destination.series: (
    'Series',
    'series',
    'Follow the reading order. Mark Signal Fire as read and undo it.',
  ),
  Destination.fresh: (
    'First visit',
    'fresh',
    'Pick the first book to start reading.',
  ),
  Destination.mix: (
    'Discovery',
    'mix',
    'Explore a collection or change the shelves on Home.',
  ),
  Destination.genre: (
    'Genres & tags',
    'genre',
    'Filter your books by subject or show only saved books.',
  ),
  Destination.collection: (
    'Collection',
    'collection',
    'Explore the collection and save it.',
  ),
  Destination.scan: (
    'Scan a passage',
    'scan',
    'Review the sample text match. The camera stays off.',
  ),
  Destination.audio: (
    'Audiobook',
    'audio',
    'Choose an audio chapter. Playback uses a silent timer.',
  ),
  Destination.podcast: (
    'Podcast',
    'podcast',
    'Choose an episode. Playback uses a silent timer.',
  ),
  Destination.page: (
    'Page reader',
    'page',
    'Read the passage or switch modes.',
  ),
  Destination.listen: (
    'Listen',
    'listen',
    'Open contents and change the narration speed. Audio stays off.',
  ),
  Destination.player: (
    'Player',
    'player',
    'Seek, pause and bookmark the current sample.',
  ),
  Destination.sound: (
    'Playback settings',
    'sound',
    'Change the narrator, speed or sleep timer.',
  ),
  Destination.timer: (
    'Sleep timer',
    'timer',
    'Set the timer or stop at the end of the chapter.',
  ),

  Destination.along: (
    'Read along',
    'along',
    'Play the silent narration to follow the words.',
  ),
  Destination.display: (
    'Display',
    'display',
    'Adjust the text, pivot and progress line.',
  ),
  Destination.queue: (
    'Contents',
    'queue',
    'Jump to a chapter or revisit a bookmark.',
  ),
  Destination.searchBook: (
    'Find in book',
    'search_book',
    'Search for map or key and open the passage.',
  ),
  Destination.bookmarks: (
    'Bookmarks',
    'bookmarks',
    'Bookmark a position or reopen a note.',
  ),
  Destination.xray: (
    'X-Ray',
    'xray',
    'Choose a character and follow the evidence.',
  ),
  Destination.mark: (
    'Select a passage',
    'mark',
    'Highlight a line, translate it or add a note.',
  ),
  Destination.word: ('Dictionary', 'word', 'Save a word and follow mentions.'),
  Destination.translate: (
    'Translate',
    'translate',
    'Change the sample language or keep the translation.',
  ),
  Destination.figure: (
    'Figure',
    'figure',
    'Read the map description and verify its source.',
  ),
  Destination.mentions: (
    'Search by meaning',
    'mentions',
    'Filter the passages through the current chapter.',
  ),
  Destination.evidence: (
    'Evidence',
    'evidence',
    'Check what the source establishes.',
  ),
  Destination.endPage: (
    'Chapter end',
    'end',
    'Return to your place or explore the chapter.',
  ),
  Destination.personalize: (
    "Edit Home",
    "personalize",
    "Add audiobooks and see the updated Home.",
  ),
  Destination.copies: (
    "Editions",
    "copies",
    "Select an edition and check your position.",
  ),
  Destination.match: ("Match copies", "match", "Compare and group two copies."),
  Destination.move: (
    "Carry over notes",
    "move",
    "Carry notes across editions.",
  ),
  Destination.loan: (
    "Borrow & return",
    "loan",
    "Borrow a book and return it early.",
  ),
  Destination.year: (
    "Year in books",
    "year",
    "Explore the year and a favorite passage.",
  ),
  Destination.welcome: (
    "Get started",
    "welcome",
    "Explore a sample library or start setup.",
  ),
  Destination.profile: (
    "Profile menu",
    "profile",
    "Switch to Robin and compare the available settings.",
  ),
  Destination.alerts: ("Alerts", "alerts", "Open a recap or mark alerts read."),
  Destination.settings: (
    "Settings",
    "settings",
    "Choose a typeface and open Display.",
  ),
  Destination.admin: (
    "Administration",
    "admin",
    "Review the scan, retry and return to Overview.",
  ),
  Destination.accounts: (
    "AI accounts",
    "accounts",
    "Choose an example account to connect or disconnect.",
  ),
  Destination.connect: (
    "Provider sign-in",
    "connect",
    "Review the sample provider access.",
  ),
  Destination.revoke: (
    "Disconnect",
    "revoke",
    "Disconnect and retry the provider confirmation.",
  ),
  Destination.approval: (
    "Approve once",
    "approval",
    "Review the selected text before allowing one request.",
  ),
  Destination.family: (
    "Household",
    "family",
    "Switch readers or review device access.",
  ),
  Destination.sources: (
    "Libraries",
    "sources",
    "Choose the preferred library and review duplicates.",
  ),
  Destination.inbox: (
    "Import inbox",
    "inbox",
    "Choose a source and check the book metadata.",
  ),
  Destination.correct: (
    "Review metadata",
    "correct",
    "Apply selected fields and undo.",
  ),
  Destination.syncPage: (
    "Sync & offline",
    "sync",
    "Keep a copy offline and review sharing.",
  ),
  Destination.send: (
    "Send to device",
    "send",
    "Select a destination and preview the transfer.",
  ),
  Destination.plugins: (
    "Extensions",
    "plugins",
    "Choose which sample services to show.",
  ),
  Destination.access: (
    "Language & access",
    "access",
    "Cycle the language sample and reduce motion.",
  ),
  Destination.fix: (
    "Setup recovery",
    "fix",
    "Try again or open the downloaded book.",
  ),
  Destination.readingPrefs: (
    "Reading",
    "reading_prefs",
    "Try larger type or adjust Focus speed.",
  ),
  Destination.appearance: (
    "Personalize",
    "appearance",
    "Choose which rows appear on Home.",
  ),
  Destination.typeface: (
    "Fonts & layout",
    "typeface",
    "Compare serif and sans serif reading samples.",
  ),
  Destination.intelligence: (
    "Intelligence",
    "intelligence",
    "Review connected accounts and default model choices.",
  ),
  Destination.voicePrefs: (
    "Voice & Ask",
    "voice_prefs",
    "Try push to talk or hands free.",
  ),
  Destination.notePrefs: (
    "Notes & export",
    "note_prefs",
    "Review note ordering and export.",
  ),
  Destination.spoilers: (
    "X-Ray & spoilers",
    "spoilers",
    "Set spoiler and note boundaries.",
  ),
  Destination.devices: (
    "Devices",
    "devices",
    "Pair a display or approve a request.",
  ),
  Destination.notifications: (
    "Notifications",
    "notifications",
    "Set a daily reading reminder.",
  ),
  Destination.server: (
    "Library & server",
    "server",
    "Inspect library sources and downloads.",
  ),
  Destination.privacy: (
    "Privacy",
    "privacy",
    "Review the information shared with a model.",
  ),
  Destination.links: (
    "Connected accounts",
    "links",
    "Review an app’s permissions.",
  ),
  Destination.identity: (
    "Account",
    "identity",
    "Review what stays when leaving.",
  ),
  Destination.about: (
    "Help & about",
    "about",
    "Preview feedback for your administrator.",
  ),
  Destination.stats: ("Your reading", "stats", "Change the daily goal."),
  Destination.libraries: (
    "Library sources",
    "libraries",
    "Set the scan schedule.",
  ),
  Destination.readers: (
    "Reader access",
    "readers",
    "Review borrowing and daily request limits.",
  ),
  Destination.auth: (
    "Sign-in methods",
    "auth",
    "Turn on the sample identity provider.",
  ),
  Destination.aiPolicy: (
    "Intelligence policy",
    "ai_policy",
    "Expand the agent services check.",
  ),
  Destination.homePolicy: (
    "Home curation",
    "home_policy",
    "Choose a featured title and preview publication.",
  ),
  Destination.registry: (
    "Extensions & registries",
    "registry",
    "Review the extension update.",
  ),
  Destination.feedback: (
    "Reader feedback",
    "feedback",
    "Write a sample reply and review it.",
  ),
  Destination.jobs: (
    "Background jobs",
    "jobs",
    "Inspect the interrupted scan and retry.",
  ),
  Destination.keys: (
    "API keys",
    "keys",
    "Choose sample permissions and an expiry.",
  ),
  Destination.host: ("Server settings", "host", "Rename the sample server."),
  Destination.join: (
    "Connect to server",
    "join",
    "Choose a nearby server or use a phone.",
  ),
  Destination.claim: (
    "Set up a server",
    "claim",
    "View setup help and link a sample library.",
  ),
  Destination.login: ("Sign in", "login", "Choose a sample reader."),
  Destination.linkLibrary: (
    "Link a library",
    "link_library",
    "Switch between Kavita, a folder and a sample import.",
  ),
  Destination.invite: (
    "Invite a reader",
    "invite",
    "Create a sample invitation.",
  ),
  Destination.pairDevice: (
    "Pair a display",
    "pair_device",
    "Approve the sample code, then unpair.",
  ),
  Destination.depart: (
    "Review account changes",
    "depart",
    "Check what a server change would remove.",
  ),
  Destination.authCode: (
    "Approve sign-in",
    "auth_code",
    "Simulate approval or try an expired code.",
  ),
  Destination.expired: (
    "Sign-in expired",
    "expired",
    "Request a fresh sample code.",
  ),
  Destination.budget: ("Plan & limits", "budget", "Review a sample receipt."),
  Destination.transfer: (
    "Import & export",
    "transfer",
    "Switch from export to import and check conflicts.",
  ),
  Destination.automation: (
    "Automations",
    "automation",
    "Review where new highlights would go.",
  ),
  Destination.token: (
    "App permissions",
    "token",
    "Review and remove app access.",
  ),
  Destination.syncService: (
    "Review sharing",
    "sync_service",
    "Choose a service and its sharing scope.",
  ),
  Destination.offline: (
    "Downloaded books",
    "offline",
    "Download the sample and read it offline.",
  ),
  Destination.hidden: (
    "Loan unavailable",
    "hidden",
    "Review the expired loan state.",
  ),
  Destination.unlink: (
    "Separate editions",
    "unlink",
    "Decide where annotations should stay.",
  ),
  Destination.enrich: (
    "Author & source review",
    "enrich",
    "Review the proposed author biography.",
  ),
  Destination.request: ("Request a book", "request", "Suggest a sample title."),
  Destination.bookMenu: (
    "Book options",
    "book_menu",
    "Save a book and inspect its editions.",
  ),
  Destination.pages: (
    "Original pages",
    "pages",
    "Zoom and page through the original text.",
  ),
  Destination.comic: (
    "Illustrated reader",
    "comic",
    "Move between panels and finish.",
  ),
  Destination.finished: (
    "Book finished",
    "finished",
    "Mark a book finished or reflect on it.",
  ),
  Destination.debrief: (
    "Reading reflection",
    "debrief",
    "Save a reflection to Notebook.",
  ),
  Destination.loading: (
    "Loading library",
    "loading",
    "Open available books or review a connection problem.",
  ),
  Destination.empty: (
    "Empty library",
    "empty",
    "Connect a collection or explore sample books.",
  ),
  Destination.wrist: (
    "Watch",
    "wrist",
    "Skip phrases and pause on a small controller.",
  ),
  Destination.drive: ("Car", "drive", "Try the large playback controls."),
  Destination.chats: (
    "Ask",
    "chats",
    "Start with a book or change the reading context.",
  ),
  Destination.manageChat: (
    "Chat options",
    "manage_chat",
    "Rename, pin or duplicate one chat.",
  ),
  Destination.compose: (
    "Context & commands",
    "compose",
    "Search and attach sources.",
  ),
  Destination.turns: (
    "Message versions",
    "turns",
    "Compare versions or continue an answer.",
  ),
  Destination.rewrite: (
    "Edit question",
    "rewrite",
    "Edit a question and request another version.",
  ),
  Destination.receipt: (
    "Turn usage",
    "receipt",
    "Inspect the example plan usage.",
  ),
  Destination.compare: (
    "Compare answers",
    "compare",
    "Compare two saved answers.",
  ),
  Destination.activity: (
    "Activity",
    "activity",
    "Stop a task and review earlier work.",
  ),
  Destination.trace: (
    "Sources & steps",
    "trace",
    "Expand the source activity and check a passage.",
  ),
  Destination.recover: (
    "Interrupted answer",
    "recover",
    "Use the dictionary while disconnected.",
  ),
  Destination.command: (
    "Voice action",
    "command",
    "Preview a voice bookmark, then undo.",
  ),
  Destination.after: (
    "End a call",
    "after",
    "Keep or discard a temporary conversation.",
  ),
  Destination.models: (
    "Model defaults",
    "models",
    "Switch between automatic and a specific model.",
  ),
  Destination.preferences: (
    "Composer preferences",
    "preferences",
    "Change how Enter works in the composer.",
  ),
  Destination.scope: (
    "Recap options",
    "scope",
    "Choose the scope, depth and perspective of your recap.",
  ),
  Destination.highlights: (
    "Highlights",
    "highlights",
    "Search or filter highlights and preview an export.",
  ),
  Destination.propose: (
    "Review AI edits",
    "propose",
    "Apply wording with or without the title change.",
  ),
  Destination.conflict: (
    "Compare drafts",
    "conflict",
    "Compare your text with a second version.",
  ),
  Destination.anchor: (
    "Moved passage",
    "anchor",
    "Compare the old and new source locations.",
  ),
  Destination.words: (
    "Vocabulary",
    "words",
    "Revisit a saved term in context.",
  ),
  Destination.due: (
    "Due cards",
    "due",
    "Reveal an answer, retry and finish the set.",
  ),
  Destination.exportPage: (
    "Export selection",
    "export",
    "Choose Markdown, CSV or JSON and inspect the preview.",
  ),
  Destination.train: (
    "Practice",
    "train",
    "Choose a format or begin a quick quiz.",
  ),
  Destination.pairs: (
    "Match pairs",
    "pairs",
    "Pair each person with the right clue.",
  ),
  Destination.order: (
    "Put in order",
    "order",
    "Arrange events in story order.",
  ),
  Destination.bank: (
    "Word bank",
    "bank",
    "Complete the sentence using the word bank.",
  ),
  Destination.boolean: (
    "True or false",
    "boolean",
    "Decide if the statement is true.",
  ),
  Destination.locate: (
    "Find the line",
    "locate",
    "Find the exact phrase that supports the inference.",
  ),
  Destination.visual: ("Image choice", "visual", "Choose the earlier event."),
  Destination.fact: (
    "Nonfiction",
    "fact",
    "Find the cause in the cited passage.",
  ),
  Destination.spoken: (
    "Voice answer",
    "spoken",
    "Choose the speaker without recording audio.",
  ),
  Destination.goal: (
    "Practice goals",
    "goal",
    "Set optional practice reminders and rewards.",
  ),
  Destination.revisions: (
    "Note history",
    "revisions",
    "Inspect and restore an earlier draft.",
  ),
  Destination.suggestions: (
    "Note suggestions",
    "suggestions",
    "Review proposed edits or dismiss and undo.",
  ),
  Destination.outbox: (
    "Pending notes",
    "outbox",
    "Retry pending work and compare drafts.",
  ),
  Destination.quoteCard: (
    "Share a quote",
    "quote_card",
    "Check the quote attribution in text-only mode.",
  ),
  Destination.savedView: (
    "Saved study",
    "saved_view",
    "Reopen a saved recap or a character relationship.",
  ),
  Destination.sceneRecap: (
    "Catch me up",
    "scene_recap",
    "Play the three moments, pause or open a citation.",
  ),
  Destination.sceneMoments: (
    "Story · second beat",
    "scene_moments",
    "Go back one moment, then switch to the short recap.",
  ),
  Destination.sceneSummary: (
    "Short recap",
    "scene_summary",
    "Switch from summary to key moments.",
  ),
  Destination.scenePeople: ("Who’s who", "scene_people", "Choose a character."),
  Destination.scenePerson: (
    "Character",
    "scene_person",
    "Inspect a person’s connections.",
  ),
  Destination.sceneLore: (
    "Explore a clue",
    "scene_lore",
    "Open a related clue.",
  ),
  Destination.sceneConnections: (
    "Relationships",
    "scene_connections",
    "Follow a relationship.",
  ),
  Destination.sceneLife: (
    "Character timeline",
    "scene_life",
    "Follow a character through the story.",
  ),
  Destination.scenePassage: (
    "Cited passage",
    "scene_passage",
    "Read the source in context.",
  ),
  Destination.sceneQuiz: (
    "Quick quiz",
    "scene_quiz",
    "Answer without typing or ask the coach.",
  ),
  Destination.sceneHint: (
    "Try again",
    "scene_hint",
    "Use the hint and choose another answer.",
  ),
  Destination.sceneFeedback: (
    "Answer",
    "scene_feedback",
    "Verify the source and move to the next question.",
  ),
  Destination.sceneHelp: (
    "Side chat",
    "scene_help",
    "Ask why the bell is different and return.",
  ),
  Destination.sceneCoach: (
    "Voice coach",
    "scene_coach",
    "Try the voice explanation without a microphone.",
  ),
  Destination.scenePortraits: (
    "Who said it?",
    "scene_portraits",
    "Identify the speaker.",
  ),
  Destination.sceneClue: (
    "Find the clue",
    "scene_clue",
    "Choose the detail that proves Jory stayed.",
  ),
  Destination.sceneResult: (
    "Quiz result",
    "scene_result",
    "Review the missed question or restart.",
  ),
  Destination.sceneReview: (
    "Review a miss",
    "scene_review",
    "Reveal the answer and verify the passage.",
  ),
  Destination.sceneExplore: (
    "Book explorer",
    "scene_explore",
    "Browse the book by character or clue.",
  ),
  Destination.sceneBio: (
    "Character biography",
    "scene_bio",
    "Explore a character’s biography.",
  ),
  Destination.sceneBond: (
    "Family & relationships",
    "scene_bond",
    "Follow a bond between characters.",
  ),
  Destination.sceneInquiry: (
    "Character question",
    "scene_inquiry",
    "Ask about the character.",
  ),
  Destination.sceneEntry: (
    "Lore entry",
    "scene_entry",
    "Check a lore entry against a passage.",
  ),
  Destination.ideas: (
    "Live brainstorm",
    "ideas",
    "Trace a connection or ask a follow-up.",
  ),
  Destination.kinship: (
    "Focus on a bond",
    "kinship",
    "Compare the first clue with a later one.",
  ),
  Destination.threadline: (
    "Evolving timeline",
    "threadline",
    "Inspect the evidence for each decision.",
  ),
  Destination.fork: (
    "What if?",
    "fork",
    "Compare the story with a different outcome.",
  ),
  Destination.contrast: (
    "Connect two books",
    "contrast",
    "Connect passages from two books.",
  ),
  Destination.research: (
    "Research consent",
    "research",
    "Inspect the query before previewing an outside source.",
  ),
  Destination.findings: (
    "Outside perspective",
    "findings",
    "Check a fictional source and keep the citation.",
  ),
  Destination.simulate: (
    "Interactive model",
    "simulate",
    "Change the price, churn and month.",
  ),
  Destination.critique: (
    "Challenge assumptions",
    "critique",
    "Challenge the assumptions behind the forecast.",
  ),
  Destination.manuscript: (
    "Working draft",
    "manuscript",
    "Edit the draft and review a proposed change.",
  ),
  Destination.slides: (
    "Presentation",
    "slides",
    "Step through the presentation.",
  ),
  Destination.lesson: (
    "Teach it back",
    "lesson",
    "Test your interpretation and correct a miss.",
  ),
  Destination.discoveries: (
    "Saved discoveries",
    "discoveries",
    "Reopen a saved conversation with its sources.",
  ),
  Destination.nudge: (
    "Suggestion controls",
    "nudge",
    "Choose when to receive suggestions.",
  ),
  Destination.livevoice: (
    "Voice interruption",
    "livevoice",
    "Interrupt a simulated voice turn.",
  ),
  Destination.handset: (
    "TV and phone",
    "handset",
    "Try the shared-screen controls.",
  ),
  Destination.proof: (
    "Source in context",
    "proof",
    "Read the passage behind an answer.",
  ),
  Destination.unavailable: (
    "Text fallback",
    "unavailable",
    "Continue the conversation without a graphic.",
  ),
  Destination.anchorIdea: (
    "From the current book",
    "anchor_idea",
    "Start from the selected book.",
  ),
  Destination.sceneHandoff: (
    "TV + phone study",
    "scene_handoff",
    "Start a companion quiz from TV.",
  ),
  Destination.sceneExplain: (
    "Explain a passage",
    "scene_explain",
    "Expand the answer, keep a note or return to reading.",
  ),
  Destination.sceneSource: (
    "View source",
    "scene_source",
    "Check a passage and open it in the reader.",
  ),
  Destination.sceneVoice: (
    "Voice",
    "scene_voice",
    "Try the simulated voice session. No microphone is active.",
  ),
  Destination.sceneListen: (
    "Listening",
    "scene_listen",
    "Interrupt, check the passage or finish the turn.",
  ),
  Destination.sceneModels: (
    "Model picker",
    "scene_models",
    "Choose a sample model and set thinking effort.",
  ),
  Destination.sceneCatalog: (
    "All models",
    "scene_catalog",
    "Search across model names and providers.",
  ),
  Destination.sceneHistory: (
    "Recent chats",
    "scene_history",
    "Search and open an earlier chat.",
  ),
  Destination.sceneAdd: (
    "Add context",
    "scene_add",
    "Choose a book or attach a passage.",
  ),
  Destination.sceneDraft: (
    "Draft with a note",
    "scene_draft",
    "Send a question with your note attached.",
  ),
  Destination.sceneNote: (
    "Saved note",
    "scene_note",
    "Edit the saved text and choose a destination.",
  ),
  Destination.scenePair: (
    "Connect phone",
    "scene_pair",
    "Preview the TV connection without a real device.",
  ),
  Destination.sceneRemote: (
    "Phone remote",
    "scene_remote",
    "Ask with a remote or try voice from a paired phone.",
  ),
  Destination.outline: (
    "Structured document",
    "outline",
    "Reorder a section or jump to a block.",
  ),
  Destination.block: (
    "Insert a block",
    "block",
    "Insert a passage, a table or a linked character.",
  ),
};
