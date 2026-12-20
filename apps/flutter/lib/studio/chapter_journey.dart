import 'book_review.dart';
import 'question_review.dart';
import 'voice_review.dart';

final chapterJourney = [
  for (final step in phoneJourney)
    if (const {'book', 'chapter'}.contains(step.$1)) step,
  (
    'explain',
    'Explain the missing bridge',
    '@explain',
    'Selected passage',
    'before:selection',
  ),
  for (final step in questionReview)
    if (const {'draft', 'source'}.contains(step.$1)) step,
  (
    'talk',
    'Talk about the same passage',
    'Talk about this passage',
    '@simulatedVoice',
    'before:talk',
  ),
  voiceReview.singleWhere((step) => step.$1 == 'answer'),
  (
    'answerBack',
    'Return to the unsent question',
    'End conversation',
    '@questionDraft',
    'before:selection',
  ),
  questionReview.singleWhere((step) => step.$1 == 'minimize'),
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
    if (const {'home', 'scroll', 'reopen', 'reverse'}.contains(step.$1)) step,
  (
    'resume',
    'Pause narration and resume the draft',
    '@restoreQuestion',
    '@questionDraft',
    'before:selection',
  ),
  (
    'quote',
    'Check the original passage',
    'Selected passage',
    'Add note',
    'before:source',
  ),
  for (final step in questionReview)
    if (const {'note', 'write', 'save'}.contains(step.$1)) step,
  (
    'hide',
    'Keep the draft beside the player',
    'Minimize',
    '@restoreQuestion',
    'kit:listen',
  ),
  ('close', 'Dismiss the sample draft', 'Close', '@silent', 'kit:listen'),
  phoneJourney.singleWhere((step) => step.$1 == 'return'),
];
