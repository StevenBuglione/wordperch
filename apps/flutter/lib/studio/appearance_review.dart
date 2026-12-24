const appearanceReview = [
  ('parchment', 'Switch to Parchment', 'Parchment', 'Customize', 'display'),
  ('larger', 'Make the text larger', 'Larger', 'Customize', 'display'),
  ('customize', 'Open Customize', 'Customize', 'Inter', 'displayLayout'),
  ('inter', 'Try Inter', 'Inter', 'Reset theme', 'displayFonts'),
  ('bold', 'Make it bold', 'Bold', 'Reset theme', 'displayFonts'),
  ('reset', 'Go back to the theme', 'Reset theme', 'Justify', 'displayLayout'),
  ('back', 'Return to the themes', 'Back', 'Harbor', 'display'),
  ('perch', 'Switch to Perch', 'Perch', 'Customize', 'display'),
  ('done', 'Return to the page', 'Close', '@page', 'reader'),
  (
    'open',
    'Reopen Themes & Settings',
    'Themes & Settings',
    'Customize',
    'display',
  ),
];

const focusStyleReview = [
  ('themes', 'Open Themes & Settings', 'Themes & Settings', 'Harbor'),
  ('harbor', 'Read in Harbor', 'Harbor', 'Larger'),
  ('size', 'Enlarge the word', 'Larger', 'Customize'),
  ('customize', 'Customize Harbor', 'Customize', 'Lines around the word'),
  ('lines', 'Add the guide lines', 'Lines around the word', 'Reset theme'),
  ('mint', 'Try a mint letter', 'Mint', 'Reset theme'),
  ('ready', 'Return to the same word', 'Close', '@paused'),
  ('play', 'Read at your pace', '@center', '@playing'),
  ('pause', 'Pause here', '@center', '@paused'),
];

const focusPaceReview = [
  ('word', 'Read a long word at full width', '@practice', '@paused'),
  (
    'conversation',
    'Follow the highlighted letter',
    'Ahead a sentence',
    '@paused',
  ),
  (
    'responsibility',
    'Compare another long word',
    'Ahead a sentence',
    '@paused',
  ),
  ('label', 'Slide up on the speed label', '@paceUp', '@paused'),
  ('open', 'Tap the speed to open the ruler', '@speed', '@ruler'),
  ('beginner', 'Try Beginner at 250 wpm', 'Beginner', '@ruler'),
  ('expert', 'Switch to Expert', 'Expert', '@ruler'),
  ('maximum', 'Reach 1,200 wpm', '@maxPace', '@ruler'),
  (
    'intermediate',
    'Return to your Intermediate speed',
    'Intermediate',
    '@ruler',
  ),
  ('scroll', 'Slide the scale to 400 wpm', '@rulerSwipe', '@ruler'),
  ('step', 'Fine-tune by 10 wpm', 'Slower', '@ruler'),
  ('dismiss', 'Keep this speed', '@dismissRuler', '@paused'),
  (
    'unexpected',
    'Check punctuation and alignment',
    'Ahead a sentence',
    '@paused',
  ),
  ('start', 'Read without controls', 'Play', '@playing'),
  ('edge', 'Slide up the right edge while reading', '@edgeSpeed', '@playing'),
  ('pause', 'Pause and review the new speed', '@center', '@paused'),
];
