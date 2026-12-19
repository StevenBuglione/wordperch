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
  'notes': ('Write', 'Notebook', ['notebook']),
  'highlights': ('Write', 'Highlights', ['highlights']),
  'settings': ('Manage', 'Settings', ['settings']),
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
  'restricted': 'Ask restricted',
};
const journeys = <String, List<(String, String, String)>>{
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
};
Display preset(String? id) =>
    Display.values.where((item) => item.name == id).firstOrNull ??
    Display.phone;
