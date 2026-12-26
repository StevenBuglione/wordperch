import 'dart:async';
import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/reader/library_session.dart';
import 'package:wordperch_playground/reader/listening/heard_page.dart';
import 'package:wordperch_playground/reader/listening/play_book.dart';
import 'package:wordperch_playground/reader/mini_player.dart';
import 'package:wordperch_playground/reader/workspace.dart';
import 'package:wordperch_playground/speech/music_output.dart';

import 'support/audiobook.dart';
import 'support/phone_tour.dart';

Json _shelf(String id, String title, {int? percent, bool playable = true}) => {
  'id': 'book-$id',
  'title': title,
  'author': 'Mara Ellison',
  'library': 'Shelf',
  'recorded': true,
  'recording': {
    'id': id,
    'alone': true,
    'playable': playable,
    'lengthMs': 100000,
    'percent': ?percent,
    'latest': false,
  },
};

class _Series {
  final first = AudiobookServer();
  final second = AudiobookServer()
    ..id = 'day-ferry'
    ..title = 'The Day Ferry';
  Json next = {
    'book': _shelf('day-ferry', 'The Day Ferry'),
    'skipped': <int>[],
  };
  int asked = 0;

  Future<http.Response?> answer(http.BaseRequest request) async {
    final path = request.url.path;
    if (path.endsWith('/next-issue')) {
      asked++;
      return http.Response(
        jsonEncode(
          path.contains('book-night-ferry') ? next : {'skipped': <int>[]},
        ),
        200,
        headers: {'content-type': 'application/json'},
      );
    }
    if (!path.contains('/audiobooks/')) return null;
    final server = path.contains('/day-ferry') ? second : first;
    return server.answer(request as http.Request);
  }
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  Future<void> playing(
    WidgetTester tester,
    _Series series,
    Future<void> Function(
      PhoneTour tour,
      LibrarySession session,
      List<Ear> ears,
    )
    body,
  ) {
    final ears = <Ear>[];
    MusicOutput next() {
      ears.add(Ear());
      return ears.last;
    }

    return runZoned(
      zoneValues: {MusicOutput: next},
      () => PhoneTour.run(
        tester,
        screen: const Size(402, 874),
        replies: {'*': series.answer},
        (tour) async {
          final session =
              (tester.state(find.byType(Workspace)) as dynamic).session
                  as LibrarySession;
          unawaited(
            playBook(
              tour.context,
              session,
              CatalogBook.fromJson(_shelf('night-ferry', 'The Night Ferry')),
            ),
          );
          await tour.settle(24);
          expect(session.heard.value?.title, 'The Night Ferry');
          await body(tour, session, ears);
          session.heard.value?.pause();
          await tour.settle(4);
        },
      ),
    );
  }

  Future<void> end(PhoneTour tour, List<Ear> ears) async {
    final ear = ears.firstWhere((ear) => ear.sounds.isNotEmpty);
    ear.signal(MusicSignal.ended);
    await tour.settle(4);
    ear.signal(MusicSignal.ended);
    await tour.settle(24);
  }

  testWidgets('the next of the series follows on the player’s page', (
    tester,
  ) async {
    final series = _Series();
    await playing(tester, series, (tour, session, ears) async {
      await end(tour, ears);
      final now = session.heard.value!;
      expect((now.title, now.playing), ('The Day Ferry', true));
      expect(find.byType(HeardPage), findsOne);
      expect(find.text('The Day Ferry'), findsWidgets);
      expect(find.text('The Night Ferry'), findsNothing);
      expect(series.first.place?['part'], 1);
      expect(ears.where((ear) => ear.playing).length, 1);
      await tester.binding.handlePopRoute();
      await tour.settle(24);
      expect(find.byType(MiniPlayer).hitTestable(), findsOne);
      expect(session.heard.value, now);
      expect(now.playing, isTrue);
    });
  });

  testWidgets('it follows in the bar too', (tester) async {
    final series = _Series();
    await playing(tester, series, (tour, session, ears) async {
      await tester.binding.handlePopRoute();
      await tour.settle(24);
      await end(tour, ears);
      final now = session.heard.value!;
      expect((now.title, now.playing), ('The Day Ferry', true));
      expect(find.byType(HeardPage), findsNothing);
      expect(find.byType(MiniPlayer).hitTestable(), findsOne);
      await tester.tapAt(
        tester
            .getCenter(find.byType(MiniPlayer).hitTestable())
            .translate(-20, 0),
      );
      await tour.settle(30);
      expect(find.byType(HeardPage), findsOne);
      expect(find.text('The Day Ferry'), findsWidgets);
    });
  });

  for (final (what, next) in [
    ('there is none', const {'skipped': <int>[]}),
    (
      'one in between is missing',
      {
        'book': _shelf('day-ferry', 'The Day Ferry'),
        'skipped': [2],
      },
    ),
    (
      'it was heard already',
      {
        'book': _shelf('day-ferry', 'The Day Ferry', percent: 100),
        'skipped': <int>[],
      },
    ),
    (
      'it can’t be played',
      {
        'book': _shelf('day-ferry', 'The Day Ferry', playable: false),
        'skipped': <int>[],
      },
    ),
  ]) {
    testWidgets('nothing follows when $what', (tester) async {
      final series = _Series()..next = next;
      await playing(tester, series, (tour, session, ears) async {
        await end(tour, ears);
        expect(series.asked, 1);
        final now = session.heard.value!;
        expect((now.title, now.playing), ('The Night Ferry', false));
      });
    });
  }
}
