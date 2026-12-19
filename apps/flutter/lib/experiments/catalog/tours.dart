import '../../presets.dart';

typedef Stop = (String group, String task, String display, bool personal);
const askStops = <Stop>[
  ('Returning reader', 'Ask after three weeks away', '', false),
  ('Returning reader', 'Catch up through your place', '', false),
  ('Returning reader', 'Follow the next story beat', '', false),
  ('Returning reader', 'See where you left off', '', false),
  ('Returning reader', 'Resume at the crossing', '', false),
  ('Curious reader', 'Start with the current book', '', false),
  ('Curious reader', 'Ask about Jory', '', false),
  ('Curious reader', 'Check the passage', '', false),
  ('Curious reader', 'Return to the same answer', '', false),
  ('Curious reader', 'Explore the relationship', '', false),
  ('Curious reader', 'Select Elin', '', false),
  ('Curious reader', 'Trace the story', '', false),
  ('Curious reader', 'Focus on the promise', '', false),
  ('Curious reader', 'Explore a hypothetical branch', '', false),
  ('Curious reader', 'Back to the story', '', false),
  ('Curious reader', 'Return to the book', '', false),
  ('Study session', 'Start an empty chat', '', false),
  ('Study session', 'Choose books', '', false),
  ('Study session', 'Ask across your library', '', false),
  ('Study session', 'Find a shared theme', '', false),
  ('Study session', 'Inspect a second source', '', false),
  ('Study session', 'Compare the two passages', '', false),
  ('Study session', 'Read the second source', '', false),
  ('Study session', 'Try a question', '', false),
  ('Study session', 'Get a hint', '', false),
  ('Study session', 'Try again', '', false),
  ('Study session', 'Turn the answer into a guide', '', false),
  ('Study session', 'Review before saving', '', true),
  ('Study session', 'Save the guide', '', false),
  ('Study session', 'Find it in Notebook', '', true),
  ('Study session', 'Reopen the linked conversation', '', false),
  ('Living room', 'Take a question to the TV', '', false),
  ('Living room', 'Choose Use phone', 'tv', false),
  ('Living room', 'Review what gets shared', 'tv', true),
  ('Living room', 'Preview the question privately', 'tv', true),
  ('Living room', 'Start voice explicitly', 'tv', false),
  ('Living room', 'Hear an answer', 'tv', false),
  ('Living room', 'Check the passage privately', 'tv', true),
  ('Living room', 'Choose whether to save', 'tv', false),
  ('Living room', 'Keep the conversation', 'tv', false),
  ('Living room', 'Continue on iPad', 'tablet', false),
  ('Living room', 'Follow the same timeline', '', false),
  ('Everyday questions', 'Start without a book', '', false),
  ('Everyday questions', 'Choose the reading context', '', true),
  ('Everyday questions', 'Ask a general question', '', true),
  ('Everyday questions', 'Get a simple answer', '', false),
  ('Everyday questions', 'Pick a model', '', true),
  ('Everyday questions', 'Attach a passage', '', true),
  ('Everyday questions', 'Choose a passage', '', true),
  ('Everyday questions', 'Draft a follow-up', '', true),
  ('Everyday questions', 'Check progress or stop', '', false),
  ('Everyday questions', 'Keep the question after a failure', '', false),
  ('Everyday questions', 'Retry in place', '', false),
  ('Everyday questions', 'Review recent chats', '', true),
  ('Everyday questions', 'Return to the answer', '', false),
];
const noteStops = <Stop>[
  ('Write a complete document', 'Start a page in Notebook', '', false),
  ('Write a complete document', 'Start with a blank page', '', true),
  (
    'Write a complete document',
    'Write your opening and add a book passage',
    '',
    true,
  ),
  ('Write a complete document', 'Organize the thought into sections', '', true),
  ('Write a complete document', 'Check the passage and links', '', true),
  ('Write a complete document', 'Add a question to revisit', '', true),
  ('Write a complete document', 'Build an evidence table', '', true),
  ('Write a complete document', 'Move through the outline', '', true),
  ('Work with a voice editor', 'Return to A promise kept', '', false),
  ('Work with a voice editor', 'Choose voice editing or dictation', '', true),
  ('Work with a voice editor', 'Talk while the page stays open', '', true),
  (
    'Work with a voice editor',
    'Restructure a paragraph while writing',
    '',
    true,
  ),
  ('Work with a voice editor', 'Interrupt and keep your wording', '', true),
  (
    'Work with a voice editor',
    'Change the instruction and review the link',
    '',
    true,
  ),
  ('Work with a voice editor', 'Apply one change and keep writing', '', true),
  (
    'Work with a voice editor',
    'Undo just the link and keep your words',
    '',
    true,
  ),
  ('Organize a research library', 'Browse 246 notes across books', '', false),
  ('Organize a research library', 'Find a heading inside a page', '', true),
  (
    'Organize a research library',
    'Save this search and compare two books',
    '',
    true,
  ),
  ('Organize a research library', 'Link the two pages', '', true),
  (
    'Organize a research library',
    'Collect both without making copies',
    '',
    true,
  ),
  (
    'Organize a research library',
    'Follow the link to A World of Tides',
    '',
    true,
  ),
  ('Organize a research library', 'See which notes link here', '', true),
  ('Organize a research library', 'Return to Time and trust', '', true),
  ('Create an intelligent document', 'Compare a story with science', '', false),
  ('Create an intelligent document', 'Build a study guide', '', false),
  (
    'Create an intelligent document',
    'Keep the complete interactive guide',
    '',
    true,
  ),
  (
    'Create an intelligent document',
    'Add your own writing beside the guide',
    '',
    true,
  ),
  ('Create an intelligent document', 'Inspect both passages', '', true),
  (
    'Create an intelligent document',
    'Add a second interactive view to this page',
    '',
    true,
  ),
  (
    'Create an intelligent document',
    'Explore the connections in the offline copy',
    '',
    true,
  ),
  (
    'Create an intelligent document',
    'Reopen the original conversation',
    '',
    false,
  ),
  ('Study and remember', 'Choose a thought to practise', '', false),
  ('Study and remember', 'Make a question from your note', '', true),
  ('Study and remember', 'Try to recall before revealing', '', false),
  ('Study and remember', 'Reveal the answer', '', false),
  ('Study and remember', 'Inspect the supporting line', '', false),
  ('Study and remember', 'Ask for a hint', '', false),
  ('Study and remember', 'Check your review history', '', false),
  ('Study and remember', 'Finish at the original note', '', true),
];
String stepId(String tour, int index) =>
    '$tour-${index.toString().padLeft(2, '0')}';
final tours = <String, Stop>{
  for (final (i, step) in askStops.indexed) stepId('ask', i): step,
  for (final (i, step) in noteStops.indexed) stepId('note', i): step,
};
Display frameFor(Display d, String name) {
  final step = tours[name];
  if (step != null) {
    final frame =
        Display.values.where((v) => v.name == step.$3).firstOrNull ?? d;
    return step.$4 && frame.couch ? Display.phone : frame;
  }
  if (['sceneHandoff', 'scenePair', 'sceneRemote'].contains(name)) {
    return Display.tv;
  }
  if (d.couch && ['block', 'outline'].contains(name)) return Display.phone;
  if (d.couch &&
      ['sceneModels', 'sceneCatalog', 'sceneAdd', 'sceneNote'].contains(name)) {
    return Display.phone;
  }
  return d;
}
