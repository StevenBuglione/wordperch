import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/notes.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/reader/book_turner.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/reading_frame.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/studio/sample_novel.dart';

import 'support/phone_tour.dart';

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final turn in ['slide', 'curl', 'fade', 'scroll']) {
    testWidgets('Words can be picked and highlighted with $turn', (
      tester,
    ) async {
      final copied = <String>[];
      tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
        SystemChannels.platform,
        (call) async {
          if (call.method == 'Clipboard.setData') {
            copied.add((call.arguments as Map)['text'] as String);
          }
          return null;
        },
      );
      await PhoneTour.run(
        tester,
        (tour) async {
          await tour.show(ReadingPage(tour.session, tour.book, null));
          await tour.settle(40);
          await tester.tapAt(const Offset(200, 430));
          await tour.settle(40);
          final body = find.byType(PageBody);
          final r = tester.widget<PageBody>(body).reader;
          final page = r.pages.current!.page(1000);
          r.seek(page.start);
          await tour.settle(40);
          final start = r.offset;

          Iterable<Annotation> notes() sync* {
            for (var at = start; at < r.text.length; at++) {
              if (r.markup!.overlap(at, at + 1) case final found?) {
                yield found;
                at = found.end;
              }
            }
          }

          EditableTextState held() => tester
              .stateList<EditableTextState>(find.byType(EditableText))
              .firstWhere((e) => !e.textEditingValue.selection.isCollapsed);

          await tester.longPressAt(const Offset(180, 420));
          await tour.settle(20);
          final value = held().textEditingValue;
          final chosen = value.selection.textInside(value.text);
          expect(chosen.trim(), isNotEmpty);
          expect(r.offset, start);

          for (var i = 0; i < 4 && find.text('Copy').evaluate().isEmpty; i++) {
            await tester.tap(find.byTooltip('More').last);
            await tour.settle(20);
          }
          await tester.tap(find.text('Copy'));
          await tour.settle(20);
          expect(copied.last, chosen.replaceAll('\u00ad', ''));
          final from = r.text.indexOf(copied.last, start);

          await tester.longPressAt(const Offset(180, 420));
          await tour.settle(20);
          await tester.tap(find.text('Highlight'));
          await tour.settle(40);
          expect(r.offset, start);
          final mark = r.markup!.overlap(start, start + 700)!;
          expect(r.text.substring(mark.start, mark.end), copied.last);
          expect(mark.start, greaterThanOrEqualTo(from));

          await tester.longPressAt(const Offset(180, 560));
          await tour.settle(20);
          final next = held().textEditingValue;
          final noted = next.selection.textInside(next.text);
          await tester.tap(find.text('Add note').first);
          await tour.settle(40);
          await tester.enterText(find.byType(EditableText).last, 'Remember');
          await tester.tap(find.text('Save'));
          await tour.settle(60);
          expect(r.offset, start);
          final note = notes().singleWhere((n) => n.body == 'Remember');
          expect(r.text.substring(note.start, note.end), noted.trim());

          if (turn == 'scroll') return;
          await tester.tapAt(const Offset(200, 300));
          await tour.settle(40);
          final turner = tester.state<BookTurnerState>(find.byType(BookTurner));
          turner.turn(next: true);
          await tour.settle(40);
          expect(r.offset, greaterThan(start));
          turner.turn(next: false);
          await tour.settle(40);
          expect(r.offset, start);
          for (final other in PageTurn.values) {
            r.restyle((look) => look.chooseTurn(other));
            await tour.settle(40);
            expect(
              r.pages.current!.indexOf(r.offset),
              r.pages.current!.indexOf(start),
              reason: other.name,
            );
          }
        },
        screen: const Size(402, 874),
        novel: SampleNovel(),
        settings: {
          'reader.turn': turn,
          'reader.layout': turn == 'scroll' ? 'scroll' : 'pages',
        },
      );
    });
  }

  testWidgets('The keyboard copies each picked word, wherever the focus is', (
    tester,
  ) async {
    final copied = <String>[];
    tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
      SystemChannels.platform,
      (call) async {
        if (call.method == 'Clipboard.setData') {
          copied.add((call.arguments as Map)['text'] as String);
        }
        return null;
      },
    );
    await PhoneTour.run(
      tester,
      screen: const Size(402, 874),
      settings: {'reader.layout': 'pages'},
      (tour) async {
        await tour.show(ReadingPage(tour.session, tour.book, null));
        await tour.settle(40);
        final frame = tester.widget<ReadingFrame>(find.byType(ReadingFrame));

        Future<void> copy(LogicalKeyboardKey held) async {
          frame.keys!.requestFocus();
          await tester.pump();
          expect(frame.keys!.hasPrimaryFocus, isTrue);
          await tester.sendKeyDownEvent(held);
          await tester.sendKeyEvent(LogicalKeyboardKey.keyC);
          await tester.sendKeyUpEvent(held);
          await tester.pump();
        }

        await copy(LogicalKeyboardKey.controlLeft);
        expect(copied, isEmpty);

        final words = <String>[];
        for (final (place, held) in [
          (const Offset(180, 420), LogicalKeyboardKey.controlLeft),
          (const Offset(120, 520), LogicalKeyboardKey.metaLeft),
          (const Offset(260, 340), LogicalKeyboardKey.controlLeft),
        ]) {
          await tester.longPressAt(place);
          await tour.settle(20);
          final picked = tester
              .stateList<EditableTextState>(find.byType(EditableText))
              .map((e) => e.textEditingValue)
              .firstWhere((value) => !value.selection.isCollapsed);
          words.add(
            picked.selection.textInside(picked.text).replaceAll('\u00ad', ''),
          );
          await copy(held);
          expect(copied, words);
        }
      },
    );
  });
}
