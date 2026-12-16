import '../presets.dart';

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
String stepId(String tour, int index) =>
    '$tour-${index.toString().padLeft(2, '0')}';
final tours = <String, Stop>{
  for (final (i, step) in askStops.indexed) stepId('ask', i): step,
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
  if (d.couch &&
      ['sceneModels', 'sceneCatalog', 'sceneAdd', 'sceneNote'].contains(name)) {
    return Display.phone;
  }
  return d;
}
