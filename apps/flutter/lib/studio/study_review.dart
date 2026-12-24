import 'sample_chapter.dart';

const studyReview = [
  ('recap', 'Catch up on the story', '@catchUp', '@cited', 'before:recapStory'),
  (
    'evidence',
    'Check the passage',
    '@cited',
    'text:Cited passage|text:Sources',
    'before:source',
  ),
  ('return', 'Return to the recap', '@back', '@cited', 'before:recapStory'),
  (
    'quiz',
    'Test your recall',
    '@quizMe',
    'answer:First question.',
    'before:quiz',
  ),
  (
    'reply',
    'Answer in your own words',
    '@quizReply',
    'answer:That’s right.',
    'before:quizReview',
  ),
];

const connectionReview = [
  (
    'follow',
    'Follow Mara’s connection to Jory',
    'Jory',
    'Chapter 1, $ferryLine',
    'before:person',
  ),
  ('back', 'Go back to Mara', 'Back', 'Back to X-Ray', 'before:person'),
  (
    'again',
    'Reopen the shared passage',
    'Jory',
    'Chapter 1, $ferryLine',
    'before:person',
  ),
  (
    'source',
    'Read the exchange in context',
    'Chapter 1, $ferryLine',
    '@citation',
    'kit:reader',
  ),
];
