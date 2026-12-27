import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/unsent_words.dart';
import 'package:wordperch_playground/domain/notebook/block.dart';
import 'package:wordperch_playground/reader/notebook/page/words_sheet.dart';
import 'package:wordperch_playground/reader/test_me/page.dart';

import 'queue_fixture.dart';
import 'support/phone_tour.dart';
import 'support/test_rounds.dart';

const _owner = 'https://books.example.reader.ann';
const _mine = 'She wants a home of her own';

class _Desk {
  final store = MemoryStore();

  UnsentWords get words => UnsentWords(store, _owner);

  List<Object?> get kept => switch (store.data[UnsentWords.keyFor(_owner)]) {
    final String raw => jsonDecode(raw) as List,
    _ => const [],
  };

  Future<void> tour(
    WidgetTester tester,
    Future<void> Function(PhoneTour tour) body,
  ) => PhoneTour.run(tester, screen: const Size(402, 874), (tour) async {
    tour.session.unsentWords = words;
    await body(tour);
  });

  Future<void> testMe(
    WidgetTester tester,
    Future<void> Function(PhoneTour tour) body, {
    String called = 'sample',
    List<Map<String, dynamic>>? asks,
  }) => tour(tester, (tour) async {
    final found = {
      ...round(asks ?? [novelWords, novelVoice]),
      'round': called,
    };
    await tour.show(
      TestPage(tour.session, tour.book, SampleRounds(), sampleRound(found)),
    );
    await tour.settle();
    await body(tour);
  });
}

Finder get _field => find.byType(TextField).hitTestable().first;
String _text(WidgetTester tester) =>
    tester.widget<TextField>(_field).controller!.text;

const _table = PageBlock(
  id: 'table',
  wire: 'table',
  text: 'Who | Where\nMara | The harbour',
  fields: {
    'cells': [
      ['Who', 'Where'],
      ['Mara', 'The harbour'],
    ],
  },
);

void main() {
  setUpAll(PhoneTour.loadFonts);

  Future<void> writes(WidgetTester tester, _Desk desk) =>
      desk.testMe(tester, (tour) async {
        if (find.byType(TextField).evaluate().isEmpty) {
          await tour.tap('Type instead');
        }
        await tester.enterText(_field, _mine);
        await tester.pump(const Duration(milliseconds: 20));
        expect(desk.kept, hasLength(1));
      });

  testWidgets('an answer in your own words is still there when the app starts '
      'again, until it is sent', (tester) async {
    final desk = _Desk();
    await writes(tester, desk);
    await desk.testMe(tester, (tour) async {
      expect(_text(tester), _mine);
      await tour.tap('Check');
      await tester.pump(const Duration(milliseconds: 20));
      expect(desk.kept, isEmpty);
    });
  });

  testWidgets('it belongs to its question and its round', (tester) async {
    final desk = _Desk();
    await writes(tester, desk);
    await desk.testMe(
      tester,
      asks: [
        {...novelWords, 'id': 'other'},
        novelVoice,
      ],
      (tour) async => expect(find.text(_mine), findsNothing),
    );
    expect(desk.kept, hasLength(1));
    await desk.testMe(tester, called: 'later', (tour) async {
      expect(find.text(_mine), findsNothing);
      expect(desk.kept, isEmpty);
    });
  });

  test('what is empty again or was changed elsewhere is not kept', () async {
    final desk = _Desk(), words = desk.words;
    await words.keep('line/a', from: ['Mara'], now: ['Mara of the harbour']);
    expect(await desk.words.find('line/a', from: ['Mara']), [
      'Mara of the harbour',
    ]);
    await words.keep('line/a', from: ['Mara'], now: ['Mara']);
    expect(desk.kept, isEmpty);
    await words.keep('line/a', from: ['Mara'], now: ['Mara of the harbour']);
    expect(await desk.words.find('line/a', from: ['Jory']), isNull);
    expect(desk.kept, isEmpty);
  });

  test('the end of a round clears that book alone', () async {
    final desk = _Desk(), words = desk.words;
    for (final id in ['test/a/1/words', 'test/a/2/words', 'test/b/1/words']) {
      await words.keep(id, from: [''], now: [_mine]);
    }
    await desk.words.clear('test/a/', except: 'test/a/2/');
    expect(desk.kept, hasLength(2));
    await desk.words.clear('test/a/');
    expect(desk.kept.single, containsPair('id', 'test/b/1/words'));
  });

  testWidgets('a tap anywhere in a table field starts writing', (tester) async {
    await _Desk().tour(tester, (tour) async {
      changeWords(tour.context, _table).ignore();
      await tour.settle(20);
      final box = find.ancestor(
        of: find.widgetWithText(TextField, 'Mara'),
        matching: find.byType(DecoratedBox),
      );
      final within = tester.getRect(box.first).deflate(3);
      for (final at in [within.topCenter, within.bottomRight]) {
        FocusManager.instance.primaryFocus?.unfocus();
        await tour.settle(2);
        expect(tester.testTextInput.isVisible, isFalse);
        await tester.tapAt(at);
        await tour.settle(2);
        expect(tester.testTextInput.isVisible, isTrue);
      }
    });
  });

  for (final (name, block, open) in [
    ('a table', _table, changeWords),
    ('a line', const PageBlock(id: 'line', text: 'Mara'), changeWords),
    (
      'an answer on a page',
      const PageBlock(id: 'asked', text: 'Why did the ferry turn back?'),
      writeAnswer,
    ),
  ]) {
    testWidgets('$name keeps what was typed into its sheet', (tester) async {
      final desk = _Desk();
      Object? done;
      Future<void> opens(PhoneTour tour) async {
        open(
          tour.context,
          block,
          unsent: tour.session.unsentWords,
        ).then((it) => done = it).ignore();
        await tour.settle(20);
      }

      await desk.tour(tester, (tour) async {
        await opens(tour);
        await tester.enterText(_field, _mine);
        await tester.pump(const Duration(milliseconds: 20));
        expect(desk.kept, hasLength(1));
      });
      expect(done, isNull);
      await desk.tour(tester, (tour) async {
        await opens(tour);
        expect(_text(tester), _mine);
        await tester.binding.handlePopRoute();
        await tour.settle(20);
        expect(find.text('Discard your changes?'), findsOneWidget);
        await tour.tap('Keep writing');
        expect(desk.kept, hasLength(1));
        await tour.tap('Done');
        await tour.settle(20);
        expect(done, isNotNull);
        expect(desk.kept, isEmpty);
      });
    });
  }
}
