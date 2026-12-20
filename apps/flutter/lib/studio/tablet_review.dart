const tabletLayouts = {
  'pad': 'portrait',
  'android': 'portrait',
  'tablet': 'landscape',
  'slate': 'landscape',
  'mini': 'landscape',
};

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
