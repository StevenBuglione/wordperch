import 'dart:async';
import 'dart:convert';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/reader/front/couch/reading_lane.dart';
import 'package:wordperch_playground/reader/library_session.dart';
import 'package:wordperch_playground/reader/listening/heard_page.dart';
import 'package:wordperch_playground/reader/reading_spot.dart';
import 'package:wordperch_playground/reader/resume_strip.dart';
import 'package:wordperch_playground/reader/workspace.dart';
import 'package:wordperch_playground/speech/music_output.dart';
import 'package:wordperch_playground/ui/phone_transport.dart';
import 'package:wordperch_playground/ui/press.dart';

import 'support/audiobook.dart';
import 'support/front_library.dart';
import 'support/phone_tour.dart';

Json _recorded({required bool alone}) => {
  ...FrontServer.book(1, status: 'reading', percent: 41),
  'recording': {
    'id': 'night-ferry',
    'alone': alone,
    'playable': true,
    'format': 'mp3',
    'lengthMs': 6 * 3600000,
    'percent': 41,
    'leftMs': 7800000,
    'latest': true,
  },
};

Future<void> _open(
  WidgetTester tester,
  Size screen,
  Json first,
  Future<void> Function(PhoneTour tour, LibrarySession session) body, {
  bool tv = false,
}) {
  final shown = {...first, if (tv) 'coverPath': '/api/v2/books/1/cover'};
  final server = FrontServer(
    [first, ...FrontServer.shelf(9).skip(2)],
    home: {
      'featured': shown,
      'reading': [shown],
      'books': [shown],
    },
  );
  final audio = AudiobookServer()..elsewhere(0, 40000);
  http.Response? answer(http.BaseRequest request) {
    if (request.url.path.endsWith('display/home')) {
      return server.call(http.Request('GET', Uri.parse('/api/v2/home')));
    }
    if (request.url.path.endsWith('books/1')) {
      return http.Response(
        jsonEncode(first),
        200,
        headers: {'content-type': 'application/json'},
      );
    }
    if (!request.url.path.endsWith('audiobooks/night-ferry')) {
      return server.call(request as http.Request);
    }
    return http.Response.bytes(
      utf8.encode(
        jsonEncode({
          'audiobook': audio.book,
          'leftOut': 0,
          'version': audio.version,
          'parts': audio.parts,
          'chapters': audio.chapters,
        }),
      ),
      200,
      headers: {'content-type': 'application/json'},
    );
  }

  return runZoned(
    zoneValues: {MusicOutput: Ear.new},
    () => PhoneTour.run(
      tester,
      screen: screen,
      tv: tv,
      replies: {'*': answer},
      (tour) async {
        final session =
            (tester.state(find.byType(Workspace)) as dynamic).session
                as LibrarySession;
        session.readingSpot.value = ReadingSpot(
          CatalogBook.fromJson(first),
          ReadingWay.listen,
          null,
          41,
        );
        await tour.settle();
        await body(tour, session);
        session.heard.value?.pause();
        await tour.settle(4);
      },
    ),
  );
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final screen in const [Size(402, 874), Size(834, 1194)]) {
    for (final alone in [true, false]) {
      final kind = alone ? 'only a recording' : 'a recording and its text';
      for (final plays in [false, true]) {
        final what = plays ? 'Play in the bar plays' : 'the bar opens';
        testWidgets('$what $kind${plays ? '' : ' paused'} at $screen', (
          tester,
        ) async {
          await _open(tester, screen, _recorded(alone: alone), (
            tour,
            session,
          ) async {
            final bar = find.byType(ResumeStrip).hitTestable();
            await tester.tap(
              plays
                  ? find.descendant(
                      of: bar,
                      matching: find.byType(PhoneTransport),
                    )
                  : find
                        .descendant(of: bar, matching: find.byType(Press))
                        .first,
            );
            await tour.settle(40);
            expect(find.byType(HeardPage), findsOneWidget);
            expect(session.heard.value?.playing, plays);
          });
        });
      }
    }

    testWidgets('a card opens a recording paused at $screen', (tester) async {
      await _open(tester, screen, _recorded(alone: true), (
        tour,
        session,
      ) async {
        session.readBook!(CatalogBook.fromJson(_recorded(alone: true)));
        await tour.settle(40);
        expect(find.byType(HeardPage), findsOneWidget);
        expect(session.heard.value?.playing, isFalse);
      });
    });

    for (final link in ['reader', 'listen']) {
      testWidgets('a $link link opens a recording paused at $screen', (
        tester,
      ) async {
        await _open(tester, screen, _recorded(alone: true), (
          tour,
          session,
        ) async {
          await tour.visit([link, '1']);
          await tour.settle(40);
          expect(find.byType(HeardPage), findsOneWidget);
          expect(session.heard.value?.playing, isFalse);
        });
      });
    }
  }

  for (final alone in [true, false]) {
    final kind = alone ? 'only a recording' : 'a recording heard last';
    testWidgets('a card in Continue Reading on a TV plays $kind', (
      tester,
    ) async {
      final book = _recorded(alone: alone);
      await _open(tester, const Size(1920, 1080), book, (tour, session) async {
        final lane = tester.widget<ReadingLane>(find.byType(ReadingLane));
        lane.start(CatalogBook.fromJson(book));
        await tour.settle(40);
        expect(find.byType(HeardPage), findsOneWidget);
        expect(session.heard.value?.playing, isTrue);
      }, tv: true);
    });

    testWidgets('the Play key on Home on a TV plays $kind', (tester) async {
      await _open(tester, const Size(1920, 1080), _recorded(alone: alone), (
        tour,
        session,
      ) async {
        await tester.sendKeyEvent(LogicalKeyboardKey.mediaPlayPause);
        await tour.settle(40);
        expect(session.heard.value?.playing, isTrue);
      }, tv: true);
    });
  }

  testWidgets('a recording after a book read by eye plays on a TV', (
    tester,
  ) async {
    final book = _recorded(alone: true);
    await _open(tester, const Size(1920, 1080), book, (tour, session) async {
      session.readNext!(CatalogBook.fromJson(book), ReadingWay.focus);
      await tour.settle(40);
      expect(session.heard.value?.playing, isTrue);
    }, tv: true);
  });

  testWidgets('a phone opens a recording paused on the TV', (tester) async {
    await _open(tester, const Size(1920, 1080), _recorded(alone: true), (
      tour,
      session,
    ) async {
      session.readFrom!(CatalogBook.fromJson(_recorded(alone: true)));
      await tour.settle(40);
      expect(find.byType(HeardPage), findsOneWidget);
      expect(session.heard.value?.playing, isFalse);
    }, tv: true);
  });
}
