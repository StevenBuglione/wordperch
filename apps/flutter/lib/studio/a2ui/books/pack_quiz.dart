import '../agent.dart';
import '../scenes.dart';
import '../studio_scene.dart';
import 'pack.dart';

StudioScene? packQuiz(BookPack book) => book.rows('quiz').isEmpty
    ? null
    : book.scene(
        'quiz',
        'Quiz',
        'What stayed with you',
        (agent) => _play(book, agent),
      );

Future<void> _play(BookPack book, MockAgent agent) async {
  final all = book.rows('quiz');
  final marks = <bool>[];
  var number = 0;
  Message ask() => {
    'question': all[number]['question'],
    'options': all[number]['options'],
    'picked': -1,
    'answer': -1,
    'note': '',
    'number': number + 1,
    'total': all.length,
    'marks': [...marks],
  };
  agent.onAction = (name, context) async {
    if (name == 'answer') {
      if (!await agent.wait(620)) return;
      final q = all[number];
      marks.add(context['picked'] == q['answer']);
      agent
        ..put(Scenes.page, '/quiz/note', q['note'])
        ..put(Scenes.page, '/quiz/marks', [...marks])
        ..put(Scenes.page, '/quiz/answer', q['answer']);
    } else if (name == 'next') {
      number++;
      if (number < all.length) {
        agent.put(Scenes.page, '/quiz', ask());
        return;
      }
      final right = marks.where((m) => m).length;
      agent.update(Scenes.page, [
        part('score', 'Score', {
          'right': right,
          'total': all.length,
          'title': right == all.length ? 'You know it well' : 'Nicely read',
          'note': 'That’s ${book.title}, up to where you are.',
        }),
        book.page(['title', 'score']),
      ]);
    }
  };
  agent.open(
    Scenes.page,
    [
      book.page(['title', 'quiz']),
      part('title', 'Heading', {'text': book.title}),
      Scenes.quizPart(),
    ],
    {'quiz': ask()},
  );
}
