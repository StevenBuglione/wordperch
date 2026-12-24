import 'dart:ui';

import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/diagnostics/last_run.dart';
import 'package:wordperch_playground/data/diagnostics/reports.dart';
import 'package:wordperch_playground/data/diagnostics/store.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/reader/reading_session.dart';
import 'package:wordperch_playground/studio/sample_novel.dart';

import 'support/phone_tour.dart';

class _Quiet implements DeviceSystem {
  @override
  String get platform => 'ios';
  @override
  Future<LastRun?> lastRun() async => null;
  @override
  Future<void> taken(int count) async {}
  @override
  void watch(void Function() more) {}
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  Future<void> read(
    WidgetTester tester,
    String turn,
    Future<void> Function(
      PhoneTour tour,
      ReadingSession r,
      String? Function() named,
    )
    body,
  ) {
    final reports = DeviceReports(
      store: MemoryReports(),
      system: _Quiet(),
      version: '1',
    );
    return PhoneTour.run(
      tester,
      (tour) async {
        await tour.show(ReadingPage(tour.session, tour.book, null));
        await tour.settle(60);
        String? named() => reports.turns.take(
          PlatformDispatcher.instance.frameData.frameNumber,
        );
        named();
        final page = tester.widget<PageBody>(find.byType(PageBody));
        await body(tour, page.reader, named);
        await reports.signedOut();
      },
      screen: const Size(402, 874),
      novel: SampleNovel(),
      reports: reports,
      settings: {
        'reader.turn': turn,
        'reader.layout': turn == 'scroll' ? 'scroll' : 'pages',
      },
    );
  }

  for (final turn in ['slide', 'curl', 'fade']) {
    testWidgets('$turn: a turning page names its frames', (tester) async {
      await read(tester, turn, (tour, r, named) async {
        await tester.pump(const Duration(milliseconds: 16));
        expect(named(), isNull);
        await tester.tapAt(const Offset(330, 500));
        for (var i = 0; i < 4; i++) {
          await tester.pump(const Duration(milliseconds: 16));
        }
        expect(named(), 'page_$turn');
        await tour.settle(60);
        named();
        await tester.pump(const Duration(milliseconds: 16));
        expect(named(), isNull);
        final hand = await tester.startGesture(const Offset(300, 500));
        await hand.moveBy(const Offset(-40, 0));
        await hand.moveBy(const Offset(-40, 0));
        await tester.pump();
        expect(named(), 'page_$turn');
        await hand.up();
        await tour.settle(60);
      });
    });
  }

  testWidgets('Scroll names the frames it moves in', (tester) async {
    await read(tester, 'scroll', (tour, r, named) async {
      await tester.pump(const Duration(milliseconds: 16));
      expect(named(), isNull);
      await tester.dragFrom(const Offset(200, 600), const Offset(0, -200));
      await tester.pump();
      expect(named(), 'page_scroll');
      await tour.settle(60);
    });
  });

  testWidgets('Focus is told apart while its page is open', (tester) async {
    await read(tester, 'slide', (tour, r, named) async {
      final reports = DeviceReports.of(r.editions.api)!;
      expect(reports.focusing!(), isFalse);
      r.mode(true);
      await tour.settle(60);
      expect(reports.focusing!(), isTrue);
      await tester.pumpWidget(const SizedBox());
      expect(reports.focusing, isNull);
    });
  });
}
