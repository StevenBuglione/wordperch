import 'book_review.dart';

final chapterJourney = [
  for (final step in phoneJourney)
    if (const {'book', 'chapter'}.contains(step.$1)) step,
  (
    'explain',
    'Explain the missing bridge',
    '@explain',
    '@bookChat',
    'before:selection',
  ),
  ('answered', 'Return to the same line', 'Back', '@page', 'kit:reader'),
  phoneJourney.singleWhere((step) => step.$1 == 'controls'),
  for (final step in passageReview)
    if (const {
      'index',
      'person',
      'back',
      'read',
      'tools',
      'modes',
      'focus',
      'switch',
      'page',
    }.contains(step.$1))
      step,
  ('bar', 'Reveal the reading bar', '@center', 'Reading mode', 'kit:reader'),
  for (final step in phoneJourney)
    if (const {'mode', 'listen', 'play'}.contains(step.$1)) step,
  (
    'dock',
    'Keep listening over the book',
    'Minimize',
    '@mini',
    'before:Read-and-listen-10',
  ),
  for (final step in phoneJourney)
    if (const {
      'home',
      'scroll',
      'reopen',
      'reverse',
      'pause',
    }.contains(step.$1))
      step,
  phoneJourney.singleWhere((step) => step.$1 == 'return'),
];
