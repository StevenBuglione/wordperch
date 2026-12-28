import 'dart:async';

import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:wordperch_playground/reader/book_scroll.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/player_pull.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/reader/reading_session.dart';
import 'package:wordperch_playground/studio/sample_novel.dart';

import 'support/phone_tour.dart';

typedef Answer = Future<http.Response?> Function();

class _Opened extends SampleNovel {
  _Opened(String href, {this.brief = false})
    : super(
        place: {
          'href': href,
          'offset': 0,
          'revision': 1,
          'editionId': 'sample-0',
        },
      );
  final bool brief;

  @override
  String text(String title) =>
      brief ? '$title\n\nThe lantern went out.' : super.text(title);
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  Future<void> read(
    WidgetTester tester,
    String href,
    Future<void> Function(PhoneTour tour, ReadingSession r) body, {
    Map<String, Answer> chapters = const {},
    bool brief = false,
    Size screen = const Size(402, 874),
  }) => PhoneTour.run(
    tester,
    (tour) async {
      final book = tour.book, session = tour.session;
      Navigator.of(tour.context)
          .push(
            ReaderRoute<void>(
              settings: const RouteSettings(name: '/reading'),
              listening: false,
              reduced: false,
              mobile: true,
              builder: (_) => ReadingPage(session, book, null),
            ),
          )
          .ignore();
      await tour.settle(40);
      await body(tour, tester.widget<PageBody>(find.byType(PageBody)).reader);
    },
    screen: screen,
    novel: _Opened(href, brief: brief),
    replies: {
      '*': (http.BaseRequest request) async =>
          chapters[request.url.pathSegments.last]?.call(),
    },
    settings: const {'reader.layout': 'scroll'},
  );

  Future<void> pullDown(
    WidgetTester tester,
    PhoneTour tour, {
    double from = 300,
  }) async {
    final finger = await tester.startGesture(Offset(200, from));
    for (var i = 0; i < 20; i++) {
      await finger.moveBy(const Offset(0, 20));
      await tester.pump(const Duration(milliseconds: 16));
    }
    await finger.up();
    await tour.settle();
  }

  for (final (size, screen) in const [
    ('a phone', Size(402, 874)),
    ('a tablet', Size(834, 1194)),
  ]) {
    for (final brief in [false, true]) {
      testWidgets(
        'A pull keeps the book open on $size while the chapter before a '
        '${brief ? 'short' : 'long'} one is still coming',
        (tester) async {
          final came = Completer<void>();
          Future<http.Response?> later() async {
            await came.future;
            return null;
          }

          await read(
            tester,
            'b',
            screen: screen,
            brief: brief,
            chapters: {'block0': later, 'block2': later},
            (tour, r) async {
              expect((r.section, r.beside[0]), (1, null));
              await pullDown(tester, tour);
              expect(find.byType(BookScroll), findsOneWidget);
              expect((r.section, r.offset), (1, 0));
              came.complete();
              await tour.settle(120);
              await pullDown(tester, tour);
              await tour.settle(40);
              expect(find.byType(BookScroll), findsOneWidget);
              expect(r.section, 0);
            },
          );
        },
      );
    }
  }

  testWidgets('The chapter before joins while something keeps moving', (
    tester,
  ) async {
    var beats = true;
    void beat(Duration _) {
      if (beats) tester.binding.scheduleFrameCallback(beat);
    }

    tester.binding.scheduleFrameCallback(beat);
    await read(tester, 'b', (tour, r) async {
      await tour.settle(120);
      expect(tester.binding.transientCallbackCount, greaterThan(0));
      await pullDown(tester, tour);
      expect(find.byType(BookScroll), findsOneWidget);
      expect(r.section, 0);
      beats = false;
    });
  });

  testWidgets('A next chapter that hangs keeps nobody from the one before', (
    tester,
  ) async {
    final never = Completer<http.Response?>();
    await read(tester, 'b', chapters: {'block2': () => never.future}, (
      tour,
      r,
    ) async {
      await tour.settle(120);
      await pullDown(tester, tour);
      expect(find.byType(BookScroll), findsOneWidget);
      expect(r.section, 0);
      never.complete(null);
    });
  });

  testWidgets('A pull at the start of the book closes it', (tester) async {
    await read(tester, 'a', (tour, r) async {
      await pullDown(tester, tour);
      expect(find.byType(BookScroll), findsNothing);
    });
  });

  testWidgets('A pull below a short first chapter closes the book', (
    tester,
  ) async {
    final never = Completer<http.Response?>();
    await read(
      tester,
      'a',
      brief: true,
      chapters: {'block1': () => never.future},
      (tour, r) async {
        await pullDown(tester, tour, from: 420);
        expect(find.byType(BookScroll), findsNothing);
        never.complete(null);
      },
    );
  });

  testWidgets('A chapter that cannot come holds nobody in the book', (
    tester,
  ) async {
    await read(
      tester,
      'b',
      chapters: {'block0': () async => http.Response('{}', 404)},
      (tour, r) async {
        await tour.settle(60);
        await pullDown(tester, tour);
        expect(find.byType(BookScroll), findsNothing);
      },
    );
  });
}
