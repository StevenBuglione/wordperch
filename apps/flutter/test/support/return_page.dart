import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/catch_ups.dart';
import 'package:wordperch_playground/data/quiet_questions.dart';
import 'package:wordperch_playground/data/test_rounds.dart';
import 'package:wordperch_playground/domain/catch_up.dart';
import 'package:wordperch_playground/domain/returning.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/reader/reading_session.dart';
import 'package:wordperch_playground/studio/sample_novel.dart';

import 'phone_tour.dart';

const _stop = 'In the kitchen the kettle was still warm.';

class SampleReturns implements CatchUps {
  SampleReturns({
    required this.away,
    this.answer = CatchUpAnswer.unasked,
    this.again = false,
    this.ends = CatchUpAnswer.ready,
  });
  final Duration away;
  final bool again;
  final CatchUpAnswer answer, ends;
  final asked = <String>[];
  int looked = 0;
  Completer<void> writing = Completer()..complete();

  static const _line = BookLine(
    'Nobody spoke on the way back. The tide had turned, and the boat knew it before they did.',
    7,
    href: 'g',
    end: 88,
  );
  static const _mark = BookLine(
    'The two maps did not match.',
    7,
    href: 'g',
    start: 120,
    end: 147,
  );
  static const plain = CatchUp(
    chapter: 8,
    lastLines: _line,
    marked: [_line, _mark],
    chapters: [
      (number: 6, title: 'Jory'),
      (number: 7, title: 'The Second Map'),
    ],
  );
  static const written = CatchUp(
    chapter: 8,
    lastLines: _line,
    short: 'Mara has the second map. Jory doesn’t know.',
    now: CatchUpItem('Mara has the second map, and Jory doesn’t know.', _line),
    open: [CatchUpItem('Who took the first map?', _line)],
    present: [CatchUpItem('Keeps the ferry', _line, name: 'Jory')],
    path: [CatchUpItem('Mara finds a door under the landing', _line)],
  );

  BookReturn _is(CatchUpAnswer answer) => BookReturn(
    story: answer == CatchUpAnswer.ready ? written : plain,
    answer: answer,
    lastRead: DateTime.now().subtract(away),
    read: const Duration(hours: 4),
    again: again,
  );

  @override
  Future<BookReturn> look(String book) async {
    looked++;
    return _is(answer);
  }

  @override
  Stream<BookReturn> ask(String book) async* {
    asked.add(book);
    yield _is(CatchUpAnswer.making);
    await writing.future;
    yield _is(ends);
  }
}

Future<void> returning(
  WidgetTester tester,
  SampleReturns returns,
  Future<void> Function(PhoneTour tour, ReadingSession r) body, {
  String appearance = 'DARK',
  double textScale = 1,
  Size screen = const Size(402, 874),
  Map<String, String> settings = const {},
  TestRounds? rounds,
  QuietQuestions? quiet,
  Map<String, Object> replies = const {},
}) => PhoneTour.run(
  tester,
  screen: screen,
  appearance: appearance,
  textScale: textScale,
  settings: settings,
  replies: {
    'me/intelligence': {
      'settings': {'default': 'auto'},
      'revision': 1,
      'models': [
        {
          'id': 'account:sample',
          'label': 'Claude Opus',
          'service': 'Claude',
          'destination': 'anthropic',
          'billing': 'claude-plan',
          'status': 'ready',
          'tasks': ['recap'],
        },
      ],
    },
    ...replies,
  },
  novel: SampleNovel(
    place: {
      ...SampleNovel.near(7, _stop),
      'savedAt':
          DateTime.now().subtract(returns.away).millisecondsSinceEpoch ~/ 1000,
    },
  ),
  (tour) async {
    tour.session
      ..catchUps = returns
      ..testRounds = rounds
      ..quietQuestions = quiet;
    await tour.visit(['book', 'test']);
    await tour.settle(20);
    await tour.tapStarting('Resume');
    await tour.settle(60);
    expect(find.byType(ReadingPage), findsOneWidget);
    await body(
      tour,
      tester.widget<PageBody>(find.byType(PageBody).first).reader,
    );
  },
);
