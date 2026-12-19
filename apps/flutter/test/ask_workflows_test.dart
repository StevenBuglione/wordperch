import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/experiments/features/ask/conversations.dart';
import 'package:wordperch_playground/experiments/presets.dart';

import 'library_test.dart' show click;
import 'review_test.dart' show start, button;

void main() {
  test(
    'changing scope or model cannot relabel a response, branch or retry',
    () {
      final s = Conversations();
      final current = ReadingScope.from(0);
      s.advance(Example.bond, current, 'First');
      s.latest!.event = 2;
      s.attach('Passage');
      s.advance(Example.wait, current, 'Second', prompt: 'My question');
      s.attach('Different');
      s.advance(Example.offline, const ReadingScope.all(), 'Changed');
      s.advance(Example.result, const ReadingScope.all(), 'Changed');
      expect(s.current.turns.length, 2);
      expect(s.latest!.prompt, 'My question');
      expect(s.latest!.model, 'Second');
      expect(s.latest!.clips, ['Passage']);
      expect(s.attachments, {'Different'});
      s.advance(Example.discover, const ReadingScope.all(), 'Third');
      expect(s.current.turns.first.model, 'First');
      expect(s.current.turns.first.scope.book, 0);
      expect(s.latest!.scope.library, isTrue);
      final original = s.current;
      s.duplicate(fork: true);
      expect(s.rewind(), isTrue);
      expect(s.rewind(), isTrue);
      expect(s.latest!.event, 2);
      s.latest!.event = 1;
      expect(original.turns.first.event, 2);
      s.dispose();
    },
  );
  for (final d in Display.values) {
    testWidgets('${d.name} return, recap, resume without autoplay', (t) async {
      await start(t, d, Scene.ask, still: true);
      await click(t, 'Catch me up');
      await click(t, 'Next');
      await click(t, 'Next');
      expect(find.text('The handoff'), findsOneWidget);
      await click(t, 'Resume reading');
      expect(find.textContaining('Mara traced'), findsWidgets);
    });
    testWidgets(
      '${d.name} explore a relationship and timeline, restore event',
      (t) async {
        await start(t, d, Scene.ask, still: true);
        await click(t, d.couch ? 'Why did Mara trust Jory?' : 'Who’s who');
        await click(t, 'Show connections');
        await click(t, 'Elin');
        await click(t, 'Timeline');
        await click(t, 'A promise kept');
        await click(t, 'What if?');
        await click(t, 'Back to the story');
        expect(find.textContaining('stayed long past his watch'), findsWidgets);
      },
    );
    testWidgets(
      '${d.name} explore the library, compare, correct and build a guide',
      (t) async {
        await start(t, d, Scene.ask, still: true);
        await click(t, 'Through Chapter 7');
        await click(t, 'My library');
        await click(t, 'Find a theme across books');
        await click(t, 'Source The Last Light');
        await click(t, 'Compare the tides');
        await click(t, 'Source A World of Tides');
        expect(
          find.text(
            '“As the Moon pulls on the ocean, the level of the water changes.”',
          ),
          findsOneWidget,
        );
        await click(t, 'Quiz me');
        await click(t, 'The River Gate');
        expect(find.textContaining('Try again.'), findsWidgets);
        await click(t, 'A World of Tides');
        await click(t, 'Make a study guide');
        expect(find.text('Reading the tide'), findsOneWidget);
        if (!d.couch) {
          await click(t, 'Save to Notebook');
          await click(t, 'Save');
          expect(find.text('Reading the tide'), findsWidgets);
        }
      },
    );
  }
  testWidgets('stop and retry without losing the original words', (t) async {
    await start(t, Display.web, Scene.ask, still: true);
    await click(t, 'Add context');
    await click(t, 'Try an interrupted reply');
    await click(t, 'Send');
    await click(t, 'Stop');
    await click(t, 'Retry');
    expect(find.text(Example.result.answer), findsOneWidget);
    expect(button('Retry'), findsNothing);
  });
}
