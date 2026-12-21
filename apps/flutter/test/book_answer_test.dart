import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/answer_saves.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/book_questions.dart';
import 'package:wordperch_playground/data/notes.dart';
import 'package:wordperch_playground/domain/book_answer.dart';
import 'package:wordperch_playground/reader/study/book_evidence.dart';

import 'reader_study_test.dart' show fixture, reply, body, source, failure;

final old = {
  'question': passageQuestion,
  'title': 'Your passage',
  'upTo': 2,
  'written': true,
  'because': 'An old promise.',
  'facts': ['A promise', 'A promise', 'An OLD PROMISE.'],
  'components': ['Summary', 'Compare'],
  'moments': [
    {...source, 'chapter': 2, 'quote': 'Mara kept the lamp.'},
    source,
    {...source, 'quote': 'Joan kept the lamp.'},
  ],
};

void main() {
  test('unknown and ambiguous layouts fall back in full', () {
    const plain = [AnswerBlock.summary, AnswerBlock.sources];
    for (final plan in [
      ['Trail', 'Unknown', 'Summary'],
      ['Summary', 'Sources', 'Compare'],
      ['Practice', 'Summary', 'Sources'],
      ['Summary', 'Summary', 'Trail'],
      ['Trail'],
      ['Recall', 'Summary', 'Practice', 'Trail'],
      ['Summary', 'Recall', 'Sources'],
      ['Recall', 'Summary', 'Trail', 'Practice'],
      ['Summary', 'trail'],
    ]) {
      expect(answerLayout(plan, 3), plain);
    }
    expect(answerLayout(['Summary', 'Compare'], 1), plain);
    expect(answerLayout([], 2, program: 'root = Stack([Other()])'), plain);
    expect(answerLayout([], 2, question: 'Review it'), [
      AnswerBlock.recall,
      ...plain,
    ]);
    expect(answerLayout([], 2), [AnswerBlock.trail, AnswerBlock.summary]);
    expect(answerLayout(['Summary', 'Trail', 'Practice'], 3), [
      AnswerBlock.summary,
      AnswerBlock.trail,
      AnswerBlock.practice,
    ]);
  });
  test('only in-scope evidence for the original question can be used', () {
    for (final input in [
      {...old, 'question': 'Different question'},
      {...old, 'upTo': 1},
      {
        ...old,
        'moments': [
          {...source, 'start': -1},
        ],
      },
      {
        ...old,
        'moments': [
          {...source, 'end': 9},
        ],
      },
    ]) {
      expect(
        () => BookAnswer.fromJson(input, passageQuestion),
        throwsFormatException,
      );
    }
    final a = BookAnswer.fromJson(old, passageQuestion);
    expect(a.ordered.map((m) => m['chapter']), [1, 1, 2]);
    expect(a.lines, ['A promise']);
    expect(a.card('Question?'), endsWith('#flashcard'));
    expect(
      missingWord('Meet Zoë in Montréal tonight'),
      'Meet Zoë in _____ tonight',
    );
    expect(missingWord('Are we?'), isNull);
  });
  testWidgets('duplicate chapter labels, last passage and practice reveal', (
    tester,
  ) async {
    final answer = BookAnswer.fromJson(old, passageQuestion);
    Json? selected;
    Future<void> show(AnswerBlock kind) async {
      await tester.pumpWidget(
        MaterialApp(
          home: Scaffold(
            body: BookEvidence(
              answer,
              kind,
              (m) => selected = m,
              key: ValueKey(kind),
              latest: true,
            ),
          ),
        ),
      );
    }

    await show(AnswerBlock.trail);
    expect(find.text('Mara kept the lamp.'), findsOneWidget);
    await tester.tap(find.text('Ch. 1 · 2'));
    await tester.pump();
    await tester.tap(find.text('Read passage'));
    expect(selected?['quote'], 'Joan kept the lamp.');
    await show(AnswerBlock.practice);
    await tester.tap(find.byType(BookEvidence));
    await tester.pump();
    expect(find.text('_____ kept the lamp.'), findsOneWidget);
  });
  for (final display in [true, false]) {
    test(
      'original note endpoint, display $display, no passage or draft',
      () async {
        int n = 0;
        final study = fixture((r) async {
          n++;
          expect(
            r.url.path,
            display
                ? '/api/v2/display/books/book/ask'
                : '/api/v2/books/book/ask',
          );
          expect(body(r), {'noteId': 'note', 'question': passageQuestion});
          return reply(old);
        }, display: display);
        final q = BookQuestions(study.api, study.reader, study.book);
        await q.explain('note', Completer<void>());
        await expectLater(
          q.explain('note', Completer<void>()..complete()),
          throwsA(failure('cancelled')),
        );
        expect(n, 1);
      },
    );
  }
  test(
    'only missing prepare plus missing study permits original note explanation',
    () async {
      for (final status in [403, 404, 405, 409, 500, 503]) {
        for (final code in ['not_found', 'provider_grant_required']) {
          int count = 0;
          final run = fixture((r) async {
            count++;
            return count == 1
                ? reply({'code': 'not_found'}, 404)
                : reply({'code': code}, status);
          }).start();
          await expectLater(
            run.read({'mode': 'explain', 'noteId': 'n'}),
            throwsA(isA<ApiFailure>()),
          );
          expect(count, 2);
          expect(
            run.unserved,
            {404, 405}.contains(status) && code == 'not_found',
          );
        }
      }
    },
  );
  test(
    'answer saves reuse their id across a lost response and deduplicate',
    () async {
      final ids = <String>[];
      final api = fixture((r) async {
        final note = body(r);
        ids.add(note['id'] as String);
        return ids.length == 1
            ? reply({}, 503)
            : reply({...note, 'bookId': 'book'});
      }).api;
      final entry = BookAnswer.fromJson(
        old,
        passageQuestion,
      ).annotation('My sentence')!;
      final saves = AnswerSaves(Annotations(api, 'user'));
      await expectLater(saves.save('book', entry), throwsA(isA<ApiFailure>()));
      expect(await saves.save('book', entry), isTrue);
      expect(await saves.save('book', entry), isFalse);
      expect(ids, [ids.first, ids.first]);
    },
  );
}
