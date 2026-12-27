import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/films.dart';
import 'package:wordperch_playground/data/watching.dart';
import 'package:wordperch_playground/reader/shelves.dart';
import 'package:wordperch_playground/reader/watch/film_told.dart';
import 'package:wordperch_playground/reader/watch/open.dart';
import 'package:wordperch_playground/reader/watch/picture.dart';

import 'support/films.dart';
import 'support/phone_tour.dart';

void _info(
  String name,
  String work,
  void Function(Finder told) sees, {
  double textScale = 1,
}) => testWidgets(name, (tester) async {
  final server = FilmServer();
  await PhoneTour.run(
    tester,
    (tour) async {
      final player = PretendPlayer();
      final session = tester
          .widget<DiscoveryView>(
            find.byType(DiscoveryView, skipOffstage: false),
          )
          .session;
      session.films.player = () => player;
      await tour.settle();
      playFilm(
        tour.context,
        session,
        VideoCard.fromJson(server.card(work)),
        (_) {},
      ).ignore();
      await tour.settle();
      player.becomes(FilmState.playing, at: const Duration(minutes: 2));
      await tour.settle(4);
      for (final key in [
        LogicalKeyboardKey.select,
        LogicalKeyboardKey.arrowDown,
      ]) {
        await tester.sendKeyEvent(key);
        await tour.settle();
      }
      sees(find.byType(FilmTold));
    },
    screen: const Size(1920, 1080),
    edges: FakeViewPadding.zero,
    tv: true,
    textScale: textScale,
    replies: server.replies,
  );
});

void main() {
  setUpAll(PhoneTour.loadFonts);

  Finder within(Finder told, Finder what) =>
      find.descendant(of: told, matching: what);

  for (final scale in [1.0, 2.0]) {
    _info(
      'Info on an episode names it and shows its picture at $scale',
      'brass-2',
      textScale: scale,
      (told) {
        final (title, _) = FilmServer.episodes[1];
        expect(within(told, find.text(title)), findsOneWidget);
        expect(
          within(told, find.textContaining('Season 1, Episode 2')),
          findsOneWidget,
        );
        expect(within(told, find.byType(FilmPicture)), findsOneWidget);
      },
    );
  }

  _info('Info on a film names it with its year', 'lamp', (told) {
    expect(within(told, find.text('The Lamp Room')), findsOneWidget);
    expect(within(told, find.textContaining('20')), findsWidgets);
    expect(within(told, find.byType(FilmPicture)), findsOneWidget);
  });
}
