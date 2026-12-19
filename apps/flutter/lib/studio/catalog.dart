import '../presets.dart';

typedef Entry = (String, String, List<String>);
const scenes = <String, Entry>{
  'home': ('Browse', 'Home', []),
  'library': ('Browse', 'Library', ['library']),
  'details': ('Browse', 'Book details', ['book', 'test']),
  'search': ('Browse', 'Search', ['search', 'Mae']),
  'author': ('Browse', 'Author', ['shelf', 'author', '003', 'Mae Linden']),
  'series': (
    'Browse',
    'Series',
    ['shelf', 'series', '12', 'The Harbour novels'],
  ),
  'reader': ('Read', 'Page', ['reader', 'test']),
  'focus': ('Read', 'Focus', ['reader', 'test']),
  'listen': ('Read', 'Listen', ['reader', 'test']),
  'ask': ('Understand', 'Ask', ['ask']),
  'chats': ('Understand', 'Conversations', ['chats']),
  'conversation': ('Understand', 'Cited answer', ['chats', 'crossing']),
  'bookAsk': ('Understand', 'Ask about a book', ['ask', 'test']),
  'recap': ('Understand', 'Chapter debrief', ['debrief', 'test', '1']),
  'notes': ('Write', 'Notebook', ['notebook']),
  'highlights': ('Write', 'Highlights', ['highlights']),
  'draft': ('Write', 'Finish a draft', ['finish-note', 'desk']),
  'versions': ('Write', 'Revision history', ['note-history', 'n']),
  'settings': ('Manage', 'Settings', ['settings']),
  'accessibility': ('Manage', 'Accessibility', ['settings', 'accessibility']),
  'intelligence': ('Manage', 'Intelligence', ['settings', 'intelligence']),
  'admin': ('Manage', 'Administration', ['admin']),
  'components': ('Design system', 'Components', []),
};
const states = {
  'standard': 'Sample library',
  'empty': 'Empty library',
  'loading': 'Slow startup',
  'error': 'Failure, then retry',
  'offline': 'Library offline',
  'long': 'Long title',
  'missing': 'No cover art',
  'owner': 'Sample owner',
  'restricted': 'Ask restricted',
};
const journeys = <String, List<(String, String, String)>>{
  'Read and listen': [
    ('Home', '@start', 'Library'),
    ('Browse your library', 'Library', 'The River Gate'),
    ('Open Search', 'Search', '@input'),
    ('Find The River Gate', '@query', 'The River Gate'),
    ('Open book details', 'The River Gate', 'Chapters'),
    ('Read chapter one', 'Chapter 1', '@page'),
    ('Reveal controls', '@center', 'Reading mode'),
    ('Choose a mode', 'Reading mode', 'Listen|text:Listen'),
    ('Switch to Listen', 'Listen|text:Listen', '@silent'),
    ('Start listening', 'Play', '@speaking'),
    ('Minimize the player', 'Minimize', '@mini'),
    ('Browse Home', 'Home', '@mini'),
    ('Scroll the shelf', '@scroll', '@mini'),
    ('Expand the player', 'Continue listening', '@speaking'),
    ('Cancel a short pull', '@cancelPull', '@speaking'),
    ('Pause', 'Pause', '@silent'),
    ('Return to your shelf', '@back', 'Home'),
    ('Revisit your search', 'Search', 'The River Gate'),
  ],
  'Read a chapter': [
    ('Home', '@start', 'Continue reading'),
    ('Inspect the book', 'Details|About the book', 'Chapters'),
    ('Open chapter one', 'Chapter 1', '@page'),
    ('Return to the book', '@back', 'Chapters'),
    ('Return home', '@back', 'Continue reading'),
  ],
  'Browse the library': [
    ('Home', '@start', 'Library'),
    ('Browse all books', 'Library', 'The River Gate'),
    ('Open the cover', 'The River Gate', 'Chapters'),
    ('Return to the shelf', '@back', 'The River Gate'),
  ],
  'Focus reading': [
    ('Resume', 'Continue reading', '@page'),
    ('Reveal controls', '@center', 'Reading mode'),
    ('Choose a mode', 'Reading mode', 'Focus'),
    ('Switch to Focus', 'Focus', '@focus'),
    ('Increase speed', '@speed', '@focus'),
    ('Play', 'Play', '@playing'),
    ('Pause', '@center', '@paused'),
  ],
  'Ask about a book': [
    ('Open Ask', 'Ask', 'Chats'),
    ('View conversations', 'Chats', 'The missing bridge, Ask, The River Gate'),
    (
      'Read a cited answer',
      'The missing bridge, Ask, The River Gate',
      'text:The River Gate · Chapter 1',
    ),
    (
      'Return to conversations',
      '@back',
      'The missing bridge, Ask, The River Gate',
    ),
  ],
  'Revisit a note': [
    ('Open Notebook', 'Notebook', '@notebook'),
    ('Review a saved note', 'The missing bridge The River Gate', '@detail'),
    ('Return to the shelf', '@library', 'The River Gate'),
  ],
};
Display preset(String? id) =>
    Display.values.where((item) => item.name == id).firstOrNull ??
    Display.phone;
