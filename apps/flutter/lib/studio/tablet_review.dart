import '../presets.dart';

final tabletLayouts = Map<String, String>.unmodifiable({
  for (final display in Display.values)
    if (display.tabletTools)
      display.name: display.landscapeTablet ? 'landscape' : 'portrait',
});

final reviewLayouts = Map<String, String>.unmodifiable({
  ...tabletLayouts,
  for (final display in Display.values)
    if (display.browserTools)
      display.name: display.sidePanels ? 'landscape' : 'portrait',
});

const tabletReview = {
  'library': [
    ('show', 'Open navigation', 'Navigation', 'Authors', 'kit:sidebar'),
    ('home', 'Return to Home', 'Home', 'Continue reading', 'kit:home'),
    (
      'overlay',
      'Browse without shifting the shelf',
      'Navigation',
      'Authors',
      'kit:sidebar',
    ),
    ('search', 'Search the library', 'Search', '@input', 'kit:search'),
    ('back', 'Keep your place on Home', 'Back', 'Continue reading', 'kit:home'),
    ('book', 'Open the book', 'Details', 'Chapters', 'kit:details'),
    (
      'panel',
      'Open navigation over the book',
      'Navigation',
      'Authors',
      'kit:sidebar',
    ),
    ('close', 'Dismiss in place', 'Close', 'Chapters', 'kit:details'),
    ('shelf', 'Return to the library', 'Library', 'Navigation', 'kit:library'),
  ],
  'listenChapters': [
    (
      'marks',
      'Check saved places',
      'Bookmarks',
      'text:No bookmarks yet.',
      'before:chapters',
    ),
    (
      'list',
      'Return to chapters',
      'Chapters',
      'text:The map room',
      'listenChapters',
    ),
    (
      'next',
      'Move to the second chapter',
      'text:The map room',
      'text:Chapter 2',
      'kit:listen',
    ),
    (
      'open',
      'Check the current chapter',
      'Contents',
      'text:The map room',
      'listenChapters',
    ),
    ('close', 'Return without playing', 'Close', 'Play', 'kit:listen'),
  ],
  'profile': [
    (
      'shortcuts',
      'Open quick settings',
      'Quick settings',
      'Back',
      'kit:settings',
    ),
    ('return', 'Return to Account', 'Back', 'Quick settings', 'kit:profile'),
    (
      'settings',
      'Open the settings workspace',
      'Settings',
      'text:App theme',
      'before:settings',
    ),
    (
      'access',
      'Inspect accessibility',
      'text:Accessibility',
      'text:Bold text',
      'before:accessibility',
    ),
    (
      'reading',
      'Return to reading preferences',
      'text:Reading',
      'text:App theme',
      'before:settings',
    ),
    ('close', 'Return to the shelf', 'Home', 'Details', 'kit:home'),
  ],
  'settings': [
    (
      'access',
      'Review accessibility',
      'text:Accessibility',
      'text:Bold text',
      'before:accessibility',
    ),
    (
      'personal',
      'Review navigation choices',
      'text:Personalize',
      'text:Show labels',
      'before:settings',
    ),
    (
      'reading',
      'Return to reading preferences',
      'text:Reading',
      'text:App theme',
      'before:settings',
    ),
  ],
};

final landscapeNavigation = [
  tabletReview['library']!.first,
  (
    'home',
    'Return Home beside navigation',
    'Home',
    'Continue reading',
    'kit:sidebar',
  ),
  ('collapse', 'Collapse the sidebar', 'Navigation', 'Details', 'kit:home'),
  ...tabletReview['library']!.skip(3),
];
