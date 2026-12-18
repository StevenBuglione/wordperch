import '../app/destination.dart';

/// Each value links a review entry to a manual task.
const stops = <Destination, (String, String)>{
  Destination.libraryPage: (
    'Library',
    'Choose a title or change the shelf and sort order.',
  ),
  Destination.find: (
    'Search',
    'Try "nroth line" or "a lighthouse last winter".',
  ),
  Destination.author: (
    'Author',
    'Browse 58 books, search within them or open a series.',
  ),
  Destination.series: (
    'Series',
    'Follow the reading order. Mark Signal Fire as read and undo it.',
  ),
  Destination.fresh: ('First visit', 'Pick the first book to start reading.'),
  Destination.mix: (
    'Discovery',
    'Explore a collection or change the shelves on Home.',
  ),
  Destination.genre: (
    'Genres & tags',
    'Filter your books by subject or show only saved books.',
  ),
  Destination.collection: ('Collection', 'Explore the collection and save it.'),
  Destination.scan: (
    'Scan a passage',
    'Review the sample text match. The camera stays off.',
  ),
  Destination.audio: (
    'Audiobook',
    'Choose an audio chapter. Playback uses a silent timer.',
  ),
  Destination.podcast: (
    'Podcast',
    'Choose an episode. Playback uses a silent timer.',
  ),
  Destination.page: ('Page reader', 'Read the passage or switch modes.'),
  Destination.listen: (
    'Listen',
    'Open contents and change the narration speed. Audio stays off.',
  ),
  Destination.player: (
    'Player',
    'Seek, pause and bookmark the current sample.',
  ),
  Destination.sound: (
    'Playback settings',
    'Change the narrator, speed or sleep timer.',
  ),
  Destination.timer: (
    'Sleep timer',
    'Set the timer or stop at the end of the chapter.',
  ),

  Destination.along: (
    'Read along',
    'Play the silent narration to follow the words.',
  ),
  Destination.display: ('Display', 'Adjust the text, pivot and progress line.'),
  Destination.queue: ('Contents', 'Jump to a chapter or revisit a bookmark.'),
  Destination.searchBook: (
    'Find in book',
    'Search for map or key and open the passage.',
  ),
  Destination.bookmarks: ('Bookmarks', 'Bookmark a position or reopen a note.'),
  Destination.xray: ('X-Ray', 'Choose a character and follow the evidence.'),
  Destination.mark: (
    'Select a passage',
    'Highlight a line, translate it or add a note.',
  ),
  Destination.word: ('Dictionary', 'Save a word and follow mentions.'),
  Destination.translate: (
    'Translate',
    'Change the sample language or keep the translation.',
  ),
  Destination.figure: (
    'Figure',
    'Read the map description and verify its source.',
  ),
  Destination.mentions: (
    'Search by meaning',
    'Filter the passages through the current chapter.',
  ),
  Destination.evidence: ('Evidence', 'Check what the source establishes.'),
  Destination.endPage: (
    'Chapter end',
    'Return to your place or explore the chapter.',
  ),
  Destination.personalize: (
    "Edit Home",
    "Add audiobooks and see the updated Home.",
  ),
  Destination.copies: (
    "Editions",
    "Select an edition and check your position.",
  ),
  Destination.match: ("Match copies", "Compare and group two copies."),
  Destination.move: ("Carry over notes", "Carry notes across editions."),
  Destination.loan: ("Borrow & return", "Borrow a book and return it early."),
  Destination.year: (
    "Year in books",
    "Explore the year and a favorite passage.",
  ),
  Destination.welcome: (
    "Get started",
    "Explore a sample library or start setup.",
  ),
  Destination.profile: (
    "Profile menu",
    "Switch to Robin and compare the available settings.",
  ),
  Destination.alerts: ("Alerts", "Open a recap or mark alerts read."),
  Destination.settings: ("Settings", "Choose a typeface and open Display."),
  Destination.admin: (
    "Administration",
    "Review the scan, retry and return to Overview.",
  ),
  Destination.accounts: (
    "AI accounts",
    "Choose an example account to connect or disconnect.",
  ),
  Destination.connect: (
    "Provider sign-in",
    "Review the sample provider access.",
  ),
  Destination.revoke: (
    "Disconnect",
    "Disconnect and retry the provider confirmation.",
  ),
  Destination.approval: (
    "Approve once",
    "Review the selected text before allowing one request.",
  ),
  Destination.family: ("Household", "Switch readers or review device access."),
  Destination.sources: (
    "Libraries",
    "Choose the preferred library and review duplicates.",
  ),
  Destination.inbox: (
    "Import inbox",
    "Choose a source and check the book metadata.",
  ),
  Destination.correct: ("Review metadata", "Apply selected fields and undo."),
  Destination.syncPage: (
    "Sync & offline",
    "Keep a copy offline and review sharing.",
  ),
  Destination.send: (
    "Send to device",
    "Select a destination and preview the transfer.",
  ),
  Destination.plugins: ("Extensions", "Choose which sample services to show."),
  Destination.access: (
    "Language & access",
    "Cycle the language sample and reduce motion.",
  ),
  Destination.fix: ("Setup recovery", "Try again or open the downloaded book."),
  Destination.readingPrefs: (
    "Reading",
    "Try larger type or adjust Focus speed.",
  ),
  Destination.appearance: ("Personalize", "Choose which rows appear on Home."),
  Destination.typeface: (
    "Fonts & layout",
    "Compare serif and sans serif reading samples.",
  ),
  Destination.intelligence: (
    "Intelligence",
    "Review connected accounts and default model choices.",
  ),
  Destination.voicePrefs: ("Voice & Ask", "Try push to talk or hands free."),
  Destination.notePrefs: ("Notes & export", "Review note ordering and export."),
  Destination.spoilers: (
    "X-Ray & spoilers",
    "Set spoiler and note boundaries.",
  ),
  Destination.devices: ("Devices", "Pair a display or approve a request."),
  Destination.notifications: ("Notifications", "Set a daily reading reminder."),
  Destination.server: (
    "Library & server",
    "Inspect library sources and downloads.",
  ),
  Destination.privacy: (
    "Privacy",
    "Review the information shared with a model.",
  ),
  Destination.links: ("Connected accounts", "Review an app’s permissions."),
  Destination.identity: ("Account", "Review what stays when leaving."),
  Destination.about: (
    "Help & about",
    "Preview feedback for your administrator.",
  ),
  Destination.stats: ("Your reading", "Change the daily goal."),
  Destination.libraries: ("Library sources", "Set the scan schedule."),
  Destination.readers: (
    "Reader access",
    "Review borrowing and daily request limits.",
  ),
  Destination.auth: (
    "Sign-in methods",
    "Turn on the sample identity provider.",
  ),
  Destination.aiPolicy: (
    "Intelligence policy",
    "Expand the agent services check.",
  ),
  Destination.homePolicy: (
    "Home curation",
    "Choose a featured title and preview publication.",
  ),
  Destination.registry: (
    "Extensions & registries",
    "Review the extension update.",
  ),
  Destination.feedback: (
    "Reader feedback",
    "Write a sample reply and review it.",
  ),
  Destination.jobs: (
    "Background jobs",
    "Inspect the interrupted scan and retry.",
  ),
  Destination.keys: ("API keys", "Choose sample permissions and an expiry."),
  Destination.host: ("Server settings", "Rename the sample server."),
  Destination.join: (
    "Connect to server",
    "Choose a nearby server or use a phone.",
  ),
  Destination.claim: (
    "Set up a server",
    "View setup help and link a sample library.",
  ),
  Destination.login: ("Sign in", "Choose a sample reader."),
  Destination.linkLibrary: (
    "Link a library",
    "Switch between Kavita, a folder and a sample import.",
  ),
  Destination.invite: ("Invite a reader", "Create a sample invitation."),
  Destination.pairDevice: (
    "Pair a display",
    "Approve the sample code, then unpair.",
  ),
  Destination.depart: (
    "Review account changes",
    "Check what a server change would remove.",
  ),
  Destination.authCode: (
    "Approve sign-in",
    "Simulate approval or try an expired code.",
  ),
  Destination.expired: ("Sign-in expired", "Request a fresh sample code."),
  Destination.budget: ("Plan & limits", "Review a sample receipt."),
  Destination.transfer: (
    "Import & export",
    "Switch from export to import and check conflicts.",
  ),
  Destination.automation: (
    "Automations",
    "Review where new highlights would go.",
  ),
  Destination.token: ("App permissions", "Review and remove app access."),
  Destination.syncService: (
    "Review sharing",
    "Choose a service and its sharing scope.",
  ),
  Destination.offline: (
    "Downloaded books",
    "Download the sample and read it offline.",
  ),
  Destination.hidden: ("Loan unavailable", "Review the expired loan state."),
  Destination.unlink: (
    "Separate editions",
    "Decide where annotations should stay.",
  ),
  Destination.enrich: (
    "Author & source review",
    "Review the proposed author biography.",
  ),
  Destination.request: ("Request a book", "Suggest a sample title."),
  Destination.bookMenu: (
    "Book options",
    "Save a book and inspect its editions.",
  ),
  Destination.pages: (
    "Original pages",
    "Zoom and page through the original text.",
  ),
  Destination.comic: ("Illustrated reader", "Move between panels and finish."),
  Destination.finished: (
    "Book finished",
    "Mark a book finished or reflect on it.",
  ),
  Destination.debrief: ("Reading reflection", "Save a reflection to Notebook."),
  Destination.loading: (
    "Loading library",
    "Open available books or review a connection problem.",
  ),
  Destination.empty: (
    "Empty library",
    "Connect a collection or explore sample books.",
  ),
  Destination.wrist: ("Watch", "Skip phrases and pause on a small controller."),
  Destination.drive: ("Car", "Try the large playback controls."),
  Destination.chats: (
    "Ask",
    "Start with a book or change the reading context.",
  ),
  Destination.manageChat: (
    "Chat options",
    "Rename, pin or duplicate one chat.",
  ),
  Destination.compose: ("Context & commands", "Search and attach sources."),
  Destination.turns: (
    "Message versions",
    "Compare versions or continue an answer.",
  ),
  Destination.rewrite: (
    "Edit question",
    "Edit a question and request another version.",
  ),
  Destination.receipt: ("Turn usage", "Inspect the example plan usage."),
  Destination.compare: ("Compare answers", "Compare two saved answers."),
  Destination.activity: ("Activity", "Stop a task and review earlier work."),
  Destination.trace: (
    "Sources & steps",
    "Expand the source activity and check a passage.",
  ),
  Destination.recover: (
    "Interrupted answer",
    "Use the dictionary while disconnected.",
  ),
  Destination.command: ("Voice action", "Preview a voice bookmark, then undo."),
  Destination.after: (
    "End a call",
    "Keep or discard a temporary conversation.",
  ),
  Destination.models: (
    "Model defaults",
    "Switch between automatic and a specific model.",
  ),
  Destination.preferences: (
    "Composer preferences",
    "Change how Enter works in the composer.",
  ),
  Destination.scope: (
    "Recap options",
    "Choose the scope, depth and perspective of your recap.",
  ),
  Destination.highlights: (
    "Highlights",
    "Search or filter highlights and preview an export.",
  ),
  Destination.propose: (
    "Review AI edits",
    "Apply wording with or without the title change.",
  ),
  Destination.conflict: (
    "Compare drafts",
    "Compare your text with a second version.",
  ),
  Destination.anchor: (
    "Moved passage",
    "Compare the old and new source locations.",
  ),
  Destination.words: ("Vocabulary", "Revisit a saved term in context."),
  Destination.due: ("Due cards", "Reveal an answer, retry and finish the set."),
  Destination.exportPage: (
    "Export selection",
    "Choose Markdown, CSV or JSON and inspect the preview.",
  ),
  Destination.train: ("Practice", "Choose a format or begin a quick quiz."),
  Destination.pairs: ("Match pairs", "Pair each person with the right clue."),
  Destination.order: ("Put in order", "Arrange events in story order."),
  Destination.bank: ("Word bank", "Complete the sentence using the word bank."),
  Destination.boolean: ("True or false", "Decide if the statement is true."),
  Destination.locate: (
    "Find the line",
    "Find the exact phrase that supports the inference.",
  ),
  Destination.visual: ("Image choice", "Choose the earlier event."),
  Destination.fact: ("Nonfiction", "Find the cause in the cited passage."),
  Destination.spoken: (
    "Voice answer",
    "Choose the speaker without recording audio.",
  ),
  Destination.goal: (
    "Practice goals",
    "Set optional practice reminders and rewards.",
  ),
  Destination.revisions: (
    "Note history",
    "Inspect and restore an earlier draft.",
  ),
  Destination.suggestions: (
    "Note suggestions",
    "Review proposed edits or dismiss and undo.",
  ),
  Destination.outbox: (
    "Pending notes",
    "Retry pending work and compare drafts.",
  ),
  Destination.quoteCard: (
    "Share a quote",
    "Check the quote attribution in text-only mode.",
  ),
  Destination.savedView: (
    "Saved study",
    "Reopen a saved recap or a character relationship.",
  ),
  Destination.sceneRecap: (
    "Catch me up",
    "Play the three moments, pause or open a citation.",
  ),
  Destination.sceneMoments: (
    "Story · second beat",
    "Go back one moment, then switch to the short recap.",
  ),
  Destination.sceneSummary: (
    "Short recap",
    "Switch from summary to key moments.",
  ),
  Destination.scenePeople: ("Who’s who", "Choose a character."),
  Destination.scenePerson: ("Character", "Inspect a person’s connections."),
  Destination.sceneLore: ("Explore a clue", "Open a related clue."),
  Destination.sceneConnections: ("Relationships", "Follow a relationship."),
  Destination.sceneLife: (
    "Character timeline",
    "Follow a character through the story.",
  ),
  Destination.scenePassage: ("Cited passage", "Read the source in context."),
  Destination.sceneQuiz: (
    "Quick quiz",
    "Answer without typing or ask the coach.",
  ),
  Destination.sceneHint: (
    "Try again",
    "Use the hint and choose another answer.",
  ),
  Destination.sceneFeedback: (
    "Answer",
    "Verify the source and move to the next question.",
  ),
  Destination.sceneHelp: (
    "Side chat",
    "Ask why the bell is different and return.",
  ),
  Destination.sceneCoach: (
    "Voice coach",
    "Try the voice explanation without a microphone.",
  ),
  Destination.scenePortraits: ("Who said it?", "Identify the speaker."),
  Destination.sceneClue: (
    "Find the clue",
    "Choose the detail that proves Jory stayed.",
  ),
  Destination.sceneResult: (
    "Quiz result",
    "Review the missed question or restart.",
  ),
  Destination.sceneReview: (
    "Review a miss",
    "Reveal the answer and verify the passage.",
  ),
  Destination.sceneExplore: (
    "Book explorer",
    "Browse the book by character or clue.",
  ),
  Destination.sceneBio: (
    "Character biography",
    "Explore a character’s biography.",
  ),
  Destination.sceneBond: (
    "Family & relationships",
    "Follow a bond between characters.",
  ),
  Destination.sceneInquiry: ("Character question", "Ask about the character."),
  Destination.sceneEntry: (
    "Lore entry",
    "Check a lore entry against a passage.",
  ),
  Destination.ideas: (
    "Live brainstorm",
    "Trace a connection or ask a follow-up.",
  ),
  Destination.kinship: (
    "Focus on a bond",
    "Compare the first clue with a later one.",
  ),
  Destination.threadline: (
    "Evolving timeline",
    "Inspect the evidence for each decision.",
  ),
  Destination.fork: ("What if?", "Compare the story with a different outcome."),
  Destination.contrast: (
    "Connect two books",
    "Connect passages from two books.",
  ),
  Destination.research: (
    "Research consent",
    "Inspect the query before previewing an outside source.",
  ),
  Destination.findings: (
    "Outside perspective",
    "Check a fictional source and keep the citation.",
  ),
  Destination.simulate: (
    "Interactive model",
    "Change the price, churn and month.",
  ),
  Destination.critique: (
    "Challenge assumptions",
    "Challenge the assumptions behind the forecast.",
  ),
  Destination.manuscript: (
    "Working draft",
    "Edit the draft and review a proposed change.",
  ),
  Destination.slides: ("Presentation", "Step through the presentation."),
  Destination.lesson: (
    "Teach it back",
    "Test your interpretation and correct a miss.",
  ),
  Destination.discoveries: (
    "Saved discoveries",
    "Reopen a saved conversation with its sources.",
  ),
  Destination.nudge: (
    "Suggestion controls",
    "Choose when to receive suggestions.",
  ),
  Destination.livevoice: (
    "Voice interruption",
    "Interrupt a simulated voice turn.",
  ),
  Destination.handset: ("TV and phone", "Try the shared-screen controls."),
  Destination.proof: (
    "Source in context",
    "Read the passage behind an answer.",
  ),
  Destination.unavailable: (
    "Text fallback",
    "Continue the conversation without a graphic.",
  ),
  Destination.anchorIdea: (
    "From the current book",
    "Start from the selected book.",
  ),
  Destination.sceneHandoff: (
    "TV + phone study",
    "Start a companion quiz from TV.",
  ),
  Destination.sceneExplain: (
    "Explain a passage",
    "Expand the answer, keep a note or return to reading.",
  ),
  Destination.sceneSource: (
    "View source",
    "Check a passage and open it in the reader.",
  ),
  Destination.sceneVoice: (
    "Voice",
    "Try the simulated voice session. No microphone is active.",
  ),
  Destination.sceneListen: (
    "Listening",
    "Interrupt, check the passage or finish the turn.",
  ),
  Destination.sceneModels: (
    "Model picker",
    "Choose a sample model and set thinking effort.",
  ),
  Destination.sceneCatalog: (
    "All models",
    "Search across model names and providers.",
  ),
  Destination.sceneHistory: (
    "Recent chats",
    "Search and open an earlier chat.",
  ),
  Destination.sceneAdd: ("Add context", "Choose a book or attach a passage."),
  Destination.sceneDraft: (
    "Draft with a note",
    "Send a question with your note attached.",
  ),
  Destination.sceneNote: (
    "Saved note",
    "Edit the saved text and choose a destination.",
  ),
  Destination.scenePair: (
    "Connect phone",
    "Preview the TV connection without a real device.",
  ),
  Destination.sceneRemote: (
    "Phone remote",
    "Ask with a remote or try voice from a paired phone.",
  ),
  Destination.outline: (
    "Structured document",
    "Reorder a section or jump to a block.",
  ),
  Destination.block: (
    "Insert a block",
    "Insert a passage, a table or a linked character.",
  ),
};
