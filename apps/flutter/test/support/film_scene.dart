import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/films.dart';
import 'package:wordperch_playground/reader/library_session.dart';
import 'package:wordperch_playground/reader/resume_strip.dart';
import 'package:wordperch_playground/reader/shelves.dart';
import 'package:wordperch_playground/reader/watch/film_strip.dart';
import 'package:wordperch_playground/reader/watch/open.dart';

import 'films.dart';
import 'phone_tour.dart';

const phoneScreen = Size(393, 852), wideScreen = Size(1179, 820);

int agoSeconds(Duration away) =>
    DateTime.now().subtract(away).millisecondsSinceEpoch ~/ 1000;

typedef Scene = ({
  PhoneTour tour,
  FilmServer server,
  List<PretendPlayer> players,
  LibrarySession session,
});

void filmVisit(
  String name,
  Future<void> Function(Scene scene) body, {
  Size screen = phoneScreen,
  double textScale = 1,
  int? watched,
  String? last,
  FakeViewPadding? edges,
}) => testWidgets(name, (tester) async {
  final server = FilmServer()
    ..remembers = true
    ..lastWatched = watched;
  if (last != null) {
    server.places.removeWhere((work, _) => work != last);
  }
  await PhoneTour.run(
    tester,
    (tour) async {
      final players = <PretendPlayer>[];
      final session = tester
          .widget<DiscoveryView>(
            find.byType(DiscoveryView, skipOffstage: false),
          )
          .session;
      session.films.player = () {
        final player = PretendPlayer();
        players.add(player);
        return player;
      };
      await tour.settle();
      await tour.tap('Library');
      await body((
        tour: tour,
        server: server,
        players: players,
        session: session,
      ));
    },
    screen: screen,
    edges: edges,
    textScale: textScale,
    replies: server.replies,
  );
});

final filmBar = find.byType(FilmStrip).hitTestable();
final bookBar = find.byType(ResumeStrip).hitTestable();

extension SceneSteps on Scene {
  WidgetTester get tester => tour.tester;
  PretendPlayer get player => players.last;

  Future<void> play(String work) async {
    playFilm(
      tour.context,
      session,
      VideoCard.fromJson(server.card(work)),
      (_) {},
    ).ignore();
    await tour.settle();
  }

  Future<void> hold() async {
    await tester.longPressAt(tester.getCenter(filmBar).translate(-20, 0));
    await tour.settle();
  }

  String get told => tester
      .widgetList<Text>(
        find.descendant(of: filmBar, matching: find.byType(Text)),
      )
      .map((one) => one.data)
      .join(' / ');
}
