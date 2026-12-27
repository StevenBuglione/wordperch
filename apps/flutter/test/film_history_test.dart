import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/films.dart';
import 'package:wordperch_playground/domain/film_days.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/library_session.dart';
import 'package:wordperch_playground/reader/shelves.dart';
import 'package:wordperch_playground/reader/watch/history_page.dart';
import 'package:wordperch_playground/reader/watch/words.dart';

import 'support/films.dart';
import 'support/phone_tour.dart';
import 'support/plain_titles.dart';

const _phone = Size(402, 874), _wide = Size(1440, 900);

FilmServer _watched() {
  final now = DateTime.now();
  final noon = DateTime(now.year, now.month, now.day, 12);
  DateTime ago(int days, int minute) =>
      DateTime(noon.year, noon.month, noon.day - days, 12, minute);
  return FilmServer()
    ..seen.addAll([
      ('lamp', ago(0, 40)),
      ('lamp', ago(0, 10)),
      ('brass-3', ago(1, 30)),
      ('brass-2', ago(1, 0)),
      ('lamp', ago(1, 0)),
    ]);
}

void _visit(
  String name,
  Future<void> Function(PhoneTour tour, FilmServer server, PretendPlayer player)
  body, {
  Size screen = _phone,
  double textScale = 1,
  FilmServer Function()? made,
}) => testWidgets(name, (tester) async {
  final server = made?.call() ?? _watched(), player = PretendPlayer();
  await PhoneTour.run(
    tester,
    (tour) async {
      final LibrarySession session = tester
          .widget<DiscoveryView>(
            find.byType(DiscoveryView, skipOffstage: false),
          )
          .session;
      session.films.player = () => player;
      await tour.settle();
      await body(tour, server, player);
    },
    screen: screen,
    textScale: textScale,
    replies: server.replies,
  );
});

Future<void> _open(PhoneTour tour) async {
  await tour.visit(['library']);
  await tour.settle(20);
  await tour.tap('Films & Series');
  await tour.tap('Watch History');
  await tour.settle(20);
  expect(plainTitles(tour.tester), isEmpty);
}

VideoFile _file(String type, String? picture, List<String> sounds) => VideoFile(
  mediaType: type,
  picture: picture,
  width: 1,
  height: 1,
  sounds: sounds,
);

void main() {
  test('a film watched twice in a day stands there once', () {
    SeenFilm<int> seen(String work, int day, int hour) =>
        (card: hour, work: work, at: DateTime(2026, 12, day, hour));
    final days = filmDays([
      seen('lamp', 27, 20),
      seen('tide', 27, 18),
      seen('lamp', 27, 9),
      seen('lamp', 26, 23),
    ]);
    expect(days.map((one) => one.$1.day), [27, 26]);
    expect(days.first.$2.map((one) => one.card), [20, 18]);
    expect(days.last.$2.map((one) => one.card), [23]);
  });

  test('a film that can’t play says what its file is', () {
    const words = ReaderStrings('en');
    String fault(String type, String? picture, List<String> sounds) =>
        filmFault(words, _file(type, picture, sounds));
    expect(
      fault('video/x-matroska', 'hevc', ['truehd', 'ac3', 'ac3']),
      'The file is MKV with HEVC video and Dolby TrueHD, Dolby Digital sound. '
      'Not every device plays that.',
    );
    expect(
      fault('video/webm', 'av1', []),
      'The file is WebM with AV1 video. Not every device plays that.',
    );
    expect(fault('video/mp4', 'h264', ['aac']), contains('may be damaged'));
    expect(fault('video/mp4', null, []), contains('couldn’t read'));
  });

  for (final (name, screen) in [('phone', _phone), ('wide', _wide)]) {
    _visit('the $name lists what was watched, by day', screen: screen, (
      tour,
      server,
      _,
    ) async {
      expect(server.asked, isNot(contains('GET history')));
      await _open(tour);
      expect(find.byType(FilmHistoryPage), findsOneWidget);
      expect(find.text('Today'), findsOneWidget);
      expect(find.text('Yesterday'), findsOneWidget);
      expect(find.text('The Lamp Room'), findsNWidgets(2));
      expect(find.text('Season 1, Episode 3 · Borrowed Time'), findsOneWidget);
      expect(find.text('Season 1, Episode 2 · Eleven Minutes'), findsOneWidget);
    });
  }

  _visit('clearing it asks first and keeps every place', (
    tour,
    server,
    _,
  ) async {
    await _open(tour);
    await tour.tap('Clear Watch History');
    await tour.tap('Cancel');
    expect(server.seen, hasLength(5));
    await tour.tap('Clear Watch History');
    await tour.tap('Clear');
    await tour.settle();
    expect(server.seen, isEmpty);
    expect(server.places['lamp'], isNotNull);
    expect(
      find.text('Films and episodes you watch appear here.'),
      findsOneWidget,
    );
    expect(find.bySemanticsLabel('Clear Watch History'), findsNothing);
  });

  _visit('large text fits', textScale: 2, (tour, _, _) async {
    await _open(tour);
    expect(find.text('The Lamp Room'), findsWidgets);
    expect(tour.tester.takeException(), isNull);
  });
}
