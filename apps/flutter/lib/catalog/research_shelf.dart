import '../features/notebook/note.dart';
import 'sample_books.dart';

/// The frozen journal uses one entry per chapter in 24 fictional books.
List<Note> researchShelf() {
  const themes = [
    'Time',
    'Memory',
    'Identity',
    'Evidence',
    'Change',
    'Trust',
    'Choice',
    'Belonging',
  ];
  const prompts = [
    'Who gets to tell the story?',
    'What did I assume at first?',
    'What does the title leave out?',
    'How much does the setting explain?',
    'An image worth revisiting',
    'A change in perspective',
    'Where does the tension come from?',
    'An unexpected parallel',
    'What remains uncertain?',
    'The strongest piece of evidence',
  ];
  return List.generate(240, (i) {
    final id = i % 24, chapter = i ~/ 24 + 1;
    final topic = themes[(id + chapter) % themes.length];
    final prompt = prompts[(id * 3 + chapter - 1) % prompts.length];
    final words = sampleBooks[id].line
        .split(' ')
        .where((word) => word.length > 3)
        .toList();
    final word = words[i % words.length].replaceFirst(RegExp(r'[.,?]+$'), '');
    return Note(
        '$word · $prompt',
        '$prompt Read “$word” again in light of ${topic.toLowerCase()}.',
        id,
        chapter,
      )
      ..tags.add(topic)
      ..folder = chapter.isOdd ? 'Questions' : 'Reading group'
      ..device = ['Web', 'Phone', 'Tablet'][id % 3];
  });
}
