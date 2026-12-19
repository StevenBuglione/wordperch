import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/experiments/app/destination.dart';
import 'package:wordperch_playground/experiments/features/study/practice_session.dart';
import 'package:wordperch_playground/experiments/features/study/quiz.dart';
import 'package:wordperch_playground/experiments/features/study/recap.dart';
import 'package:wordperch_playground/presets.dart';

import 'library_test.dart' show click, visit;
import 'review_test.dart' show button;

void main() {
  for (final (page, drill) in drills.entries.map((e) => (e.key, e.value))) {
    test('${page.name} correct answer and reset', () {
      final a = Attempt(page);
      for (final index in drill.solution) {
        a.choose(index);
      }
      expect(a.solved, isTrue);
      a.reset();
      expect(a.solved, isFalse);
      a.dispose();
    });
  }
  test('same-side pair changes selection, wrong pair gives hint', () {
    final a = Attempt(Destination.pairs);
    a.choose(0);
    a.choose(2);
    a.choose(3);
    expect(a.retry, isTrue);
    a.choose(1);
    a.choose(2);
    expect(a.matched, {1, 2});
    a.dispose();
  });
  for (final d in Display.values) {
    testWidgets('${d.name} quiz, coaching, review, recap and drills', (
      t,
    ) async {
      for (final target in {
        ...quizRoutes,
        ...recapRoutes,
        ...Destination.values.where((p) => p.area == Area.practise),
      }) {
        await visit(t, d, target);
        expect(t.takeException(), isNull, reason: target.name);
      }
    });
  }
  testWidgets(
    'from chapter end, wrong attempt, coach, correction, score and review',
    (t) async {
      await visit(t, Display.phone, Destination.endPage);
      for (final label in [
        'Quick quiz',
        'The ferry bell',
        'Explain',
        'Why not the bell?',
        'Back to quiz',
        'The tide lines',
        'Next',
        'Elin',
        'Next',
        'Past his watch',
        'Finish',
      ]) {
        await click(t, label);
      }
      expect(find.textContaining('2 of 3 on the first try'), findsOneWidget);
      await click(t, 'Review a tricky one');
      await click(t, 'Show answer');
      expect(find.textContaining('Each line on the map'), findsOneWidget);
      await click(t, 'Got it');
      expect(button('Review a tricky one'), findsNothing);
      await click(t, 'Play again');
      expect(button('The ferry bell'), findsOneWidget);
    },
  );
  testWidgets(
    'recap switches view without extra Back steps and stops leaving screen',
    (t) async {
      await visit(t, Display.web, Destination.scope);
      await click(t, 'Preview recap');
      await click(t, 'Play recap');
      await t.pump(const Duration(seconds: 5));
      await t.pumpAndSettle();
      expect(find.text('A promise kept'), findsOneWidget);
      await click(t, 'Short recap');
      await click(t, 'Key moments');
      await click(t, 'Back');
      expect(find.text('Where should we start?'), findsOneWidget);
    },
  );
}
