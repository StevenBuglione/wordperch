import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/contents/rows.dart';
import 'package:wordperch_playground/reader/contents/sheet.dart';
import 'package:wordperch_playground/reader/highlights/passage.dart';
import 'package:wordperch_playground/reader/note_list.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/studio/sample_novel.dart';
import 'package:wordperch_playground/ui/press.dart';

import 'support/phone_tour.dart';

const _screen = Size(402, 874);

Future<List<Object?>> _pick(PhoneTour tour, Finder held, String choice) async {
  final tester = tour.tester;
  final felt = <Object?>[];
  tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
    SystemChannels.platform,
    (call) async {
      if (call.method.startsWith('Haptic')) felt.add(call.arguments);
      return null;
    },
  );
  final from = tester.getCenter(held);
  final finger = await tester.startGesture(from);
  await tour.settle(8);
  final row = tester.getCenter(find.text(choice).hitTestable());
  await finger.moveTo(Offset.lerp(from, row, .5)!);
  await tour.settle(1);
  await finger.moveTo(row);
  await tour.settle(1);
  await finger.up();
  await tour.settle(16);
  return felt;
}

List<String> _words(WidgetTester tester, Finder within) => [
  for (final word in tester.widgetList<Text>(
    find.descendant(of: within, matching: find.byType(Text)),
  ))
    ?word.data,
];

void main() {
  setUpAll(PhoneTour.loadFonts);

  Future<void> contents(
    WidgetTester tester,
    Future<void> Function(PhoneTour tour) body,
  ) => PhoneTour.run(
    tester,
    screen: _screen,
    novel: SampleNovel(),
    settings: const {'reader.turn': 'slide', 'reader.layout': 'pages'},
    (tour) async {
      await tour.show(ReadingPage(tour.session, tour.book, null));
      await tour.settle(60);
      await tester.tapAt(const Offset(350, 822));
      await tour.settle(12);
      await tour.tap('Contents');
      await body(tour);
    },
  );

  testWidgets('one touch on a chapter listens from there', (tester) async {
    await contents(tester, (tour) async {
      final r = tester
          .widget<PageBody>(find.byType(PageBody, skipOffstage: false))
          .reader;
      final row = find.byType(ChapterRow).hitTestable().at(2);
      final felt = await _pick(tour, row, 'Listen from here');
      expect(find.byType(ContentsSheet), findsNothing);
      expect((r.section, r.listening), (2, true));
      expect(felt.first, 'HapticFeedbackType.mediumImpact');
      expect(felt, contains('HapticFeedbackType.selectionClick'));
    });
  });

  testWidgets('one touch on a chapter reads from there', (tester) async {
    await contents(tester, (tour) async {
      final r = tester
          .widget<PageBody>(find.byType(PageBody, skipOffstage: false))
          .reader;
      final row = find.byType(ChapterRow).hitTestable().at(1);
      await _pick(tour, row, 'Read from here');
      expect(find.byType(ContentsSheet), findsNothing);
      expect((r.section, r.listening), (1, false));
    });
  });

  testWidgets('one touch on a note pins it', (tester) async {
    await PhoneTour.run(tester, screen: _screen, (tour) async {
      await tour.tap('Notebook');
      await tour.tap('All highlights and notes');
      final row = find
          .descendant(
            of: find.byType(NoteList),
            matching: find.byWidgetPredicate(
              (widget) => widget is Press && widget.onLongPress != null,
            ),
          )
          .hitTestable()
          .first;
      await _pick(tour, row, 'Pin note');
      final finger = await tester.startGesture(tester.getCenter(row));
      await tour.settle(8);
      await finger.up();
      await tour.settle(4);
      expect(find.text('Unpin note').hitTestable(), findsOneWidget);
      await tour.tap('Select notes');
      final list = tester.widget<NoteList>(find.byType(NoteList).hitTestable());
      expect(list.chosen, hasLength(1));
    });
  });

  testWidgets('a held highlight can be read in its book or copied', (
    tester,
  ) async {
    await PhoneTour.run(tester, screen: _screen, (tour) async {
      await tour.tap('Notebook');
      await tour.tap('All highlights and notes');
      await tour.tap('Highlights');
      final row = find.byType(Passage).hitTestable().first;
      final words = _words(tester, row);
      Object? copied;
      final felt = await _pick(tour, row, 'Copy');
      tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
        SystemChannels.platform,
        (call) async {
          if (call.method == 'Clipboard.setData') {
            copied = (call.arguments as Map)['text'];
          }
          return null;
        },
      );
      expect(felt.first, 'HapticFeedbackType.mediumImpact');
      await _pickQuietly(tour, row, 'Copy');
      expect(words, contains(copied));
    });
  });
}

Future<void> _pickQuietly(PhoneTour tour, Finder held, String choice) async {
  final tester = tour.tester;
  final finger = await tester.startGesture(tester.getCenter(held));
  await tour.settle(8);
  await finger.up();
  await tour.settle(4);
  await tester.tap(find.text(choice).hitTestable());
  await tour.settle(12);
}
