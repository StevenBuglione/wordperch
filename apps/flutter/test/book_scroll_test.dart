import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:wordperch_playground/reader/book_scroll.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/reader/reading_session.dart';
import 'package:wordperch_playground/studio/sample_novel.dart';

import 'support/phone_tour.dart';

class _LongChapter extends SampleNovel {
  _LongChapter(int from)
    : super(
        place: {
          'href': 'a',
          'offset': from,
          'revision': 1,
          'editionId': 'sample-0',
        },
      );

  @override
  String text(String title) =>
      '$title\n\n${'The lantern by the quay glowed steadily. ' * 260}';
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  Future<void> read(
    WidgetTester tester,
    Future<void> Function(PhoneTour tour, ReadingSession r) body, {
    Map<String, Object> replies = const {},
    SampleNovel? novel,
  }) => PhoneTour.run(
    tester,
    (tour) async {
      await tour.show(ReadingPage(tour.session, tour.book, null));
      await tour.settle(40);
      await tester.tapAt(const Offset(200, 430));
      await tour.settle(40);
      await body(tour, tester.widget<PageBody>(find.byType(PageBody)).reader);
    },
    screen: const Size(402, 874),
    novel: novel ?? SampleNovel(),
    replies: replies,
    settings: const {'reader.layout': 'scroll'},
  );

  Map<String, double> lines(WidgetTester tester) => {
    for (final text in tester.elementList(find.byType(EditableText)))
      (text.widget as EditableText).controller.text:
          (text.renderObject! as RenderBox).localToGlobal(Offset.zero).dy,
  };

  Future<void> scroll(
    WidgetTester tester,
    double by, {
    ValueChanged<double>? shifted,
  }) async {
    final hand = await tester.startGesture(const Offset(200, 450));
    await hand.moveBy(Offset(0, by.sign * 20));
    await tester.pump(const Duration(milliseconds: 16));
    for (var i = 0; i < 10; i++) {
      final before = lines(tester);
      await hand.moveBy(Offset(0, by / 10));
      await tester.pump(const Duration(milliseconds: 16));
      await tester.pump(const Duration(milliseconds: 16));
      for (final MapEntry(key: words, value: top) in lines(tester).entries) {
        if (before[words] case final was?) shifted?.call(top - was - by / 10);
      }
    }
    await hand.up();
    await tester.pump(const Duration(milliseconds: 16));
  }

  testWidgets('Scrolling up past a chapter start brings in the end before it', (
    tester,
  ) async {
    await read(tester, (tour, r) async {
      await r.load(1, 0);
      await tour.settle(120);
      final last = r.beside[0]!.source.length;
      final done = {...r.completed};
      for (var i = 0; i < 6 && r.section == 1; i++) {
        await scroll(
          tester,
          120,
          shifted: (by) => expect(by.abs(), lessThan(.6)),
        );
      }
      await tour.settle(40);
      expect(r.section, 0);
      expect(r.offset, greaterThan(last * .8));
      expect(r.completed, done);
      for (var i = 0; i < 4; i++) {
        await scroll(
          tester,
          -300,
          shifted: (by) => expect(by.abs(), lessThan(.6)),
        );
      }
      await tour.settle(40);
      expect(r.section, 1);
      expect(find.byType(BookScroll), findsOneWidget);
    });
  });

  for (final from in const [0, 4000]) {
    testWidgets('Scrolling on from $from keeps the place', (tester) async {
      await read(tester, novel: _LongChapter(from), (tour, r) async {
        await tour.settle(60);
        expect(r.offset, from);
        var last = r.offset;
        Future<void> go(double by, int count) async {
          for (var i = 0; i < count; i++) {
            await scroll(tester, by);
            await tour.settle(60);
            expect(
              (r.offset - last) * -by.sign,
              inInclusiveRange(200, 1500),
              reason: 'from $last to ${r.offset}',
            );
            last = r.offset;
          }
        }

        await go(-500, 5);
        await go(500, from == 0 ? 3 : 8);
      });
    });
  }

  testWidgets('Scrolling down past a chapter end brings in the next', (
    tester,
  ) async {
    var asked = 0;
    await read(
      tester,
      replies: {
        'editions/test/chapters/complete': () {
          asked++;
          return http.Response(
            '{"error":{"code":"chapter_not_read"}}',
            409,
            headers: {'content-type': 'application/json'},
          );
        },
      },
      (tour, r) async {
        final last = r.pages.current!.page(r.text.length).start;
        r.seek(last);
        await tour.settle(120);
        for (var i = 0; i < 5 && r.section == 0; i++) {
          await scroll(
            tester,
            -300,
            shifted: (by) => expect(by.abs(), lessThan(.6)),
          );
        }
        await tour.settle(40);
        expect(r.section, 1);
        expect(r.offset, lessThan(1500));
        await tour.settle(200);
        expect(asked, 1);
        for (var i = 0; i < 8 && r.section == 1; i++) {
          await scroll(tester, 300);
        }
        await tour.settle(200);
        expect(r.section, 0);
        expect(asked, 1);
        expect(r.completed, isEmpty);
      },
    );
  });

  testWidgets('Words can be picked in the chapter that is coming up', (
    tester,
  ) async {
    await read(tester, (tour, r) async {
      await r.load(1, 0);
      await tour.settle(120);
      await scroll(tester, 300);
      await scroll(tester, 200);
      await tour.settle(40);
      expect(r.section, 0);
      final before = lines(tester);
      await tester.longPressAt(const Offset(180, 720));
      await tour.settle(20);
      expect(r.section, 1);
      expect(find.text('Add note'), findsWidgets);
      for (final MapEntry(key: words, value: top) in lines(tester).entries) {
        if (before[words] case final was?) expect(top, closeTo(was, .6));
      }
    });
  });
}
