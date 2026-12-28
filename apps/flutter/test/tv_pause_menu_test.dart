import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/films.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/data/watching.dart';
import 'package:wordperch_playground/reader/details.dart';
import 'package:wordperch_playground/reader/front/seated_cover.dart';
import 'package:wordperch_playground/reader/library_session.dart';
import 'package:wordperch_playground/reader/tv/pause/cards.dart';
import 'package:wordperch_playground/reader/tv/pause/info.dart';
import 'package:wordperch_playground/reader/tv/pause/view.dart';
import 'package:wordperch_playground/reader/watch/open.dart';
import 'package:wordperch_playground/reader/workspace.dart';
import 'package:wordperch_playground/studio/sample_novel.dart';
import 'package:wordperch_playground/ui/glass_menu.dart';

import 'support/couch.dart';
import 'support/films.dart';
import 'support/phone_tour.dart';
import 'support/recording.dart';
import 'support/tv_sofa.dart';

Finder _heading(Finder told, String title) => find.descendant(
  of: told,
  matching: find.byWidgetPredicate(
    (one) => one is Text && one.data == title && one.style?.fontSize == 34,
  ),
);

Rect _spot(WidgetTester tester, String name) => tester.getRect(
  find.byWidgetPredicate(
    (one) => one is PauseSpot && one.name.startsWith(name),
  ),
);

Finder _card(String name) =>
    find.byWidgetPredicate((one) => one is PauseSpot && one.name == name);

Rect _menu(WidgetTester tester) => tester.getRect(find.byType(GlassMenuReveal));

void _standsAt(WidgetTester tester, String button) {
  final menu = _menu(tester), spot = _spot(tester, button);
  expect(menu.bottom, closeTo(spot.top - 8, 1), reason: button);
  expect(menu.right, closeTo(spot.right, 1), reason: button);
  expect(menu.width, lessThan(500));
  expect(menu.top, greaterThanOrEqualTo(0));
}

String _lit(TvSofa sofa) => {
  for (final spot in sofa.tester.widgetList<PauseSpot>(find.byType(PauseSpot)))
    if (spot.lit) spot.name,
  ...Couch(sofa.tester).lit,
}.single;

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final scale in [1.0, 2.0]) {
    testWidgets('Speed opens at its button on the one in use at $scale', (
      tester,
    ) async {
      await TvSofa.run(tester, textScale: scale, (sofa) async {
        await sofa.open();
        sofa.controls.setMode(ReadingWay.focus);
        await sofa.tour.settle();
        final before = sofa.controls.speed!;
        await sofa.press(Remote.arrowUp);
        await sofa.press(Remote.arrowRight);
        await sofa.press(Remote.select);
        await sofa.tour.settle();
        _standsAt(tester, 'Speed');
        expect(_lit(sofa), '$before words a minute');
        await tester.pump(const Duration(milliseconds: 5500));
        await sofa.press(Remote.escape);
        await sofa.tour.settle();
        expect(find.byType(GlassMenuReveal), findsNothing);
        await tester.pump(const Duration(seconds: 4));
        await sofa.tour.settle(4);
        expect(_lit(sofa), startsWith('Speed'));
        expect(find.byType(PauseView), findsOneWidget);
        expect(sofa.controls.speed, before);
      }, novel: SampleNovel(place: SampleNovel.near(4, 'current,')));
    });
  }

  testWidgets('Info on a book has its cover and title', (tester) async {
    await TvSofa.run(tester, (sofa) async {
      await sofa.open();
      sofa.controls.setMode(ReadingWay.focus);
      await sofa.tour.settle();
      await sofa.press(Remote.arrowDown);
      final told = find.byType(PauseInfo);
      final title = tester.widget<PauseInfo>(told).book.title;
      expect(_heading(told, title), findsOneWidget);
      final cover = find.descendant(
        of: told,
        matching: find.byType(SeatedCover),
      );
      expect(tester.getSize(cover).height, PauseStrip.tall);
    }, novel: SampleNovel(place: SampleNovel.near(4, 'current,')));
  });

  testWidgets('an audiobook’s files without a title are parts of it', (
    tester,
  ) async {
    await TvSofa.run(tester, (sofa) async {
      final session =
          (tester.state(find.byType(Workspace)) as dynamic).session
              as LibrarySession;
      session.playRecording!(
        Recording(names: const ['Harbour', null, 'Chapter 7: Lights'])
          ..chapterHere = 0
          ..playing = false,
      );
      await sofa.tour.settle(20);
      await sofa.press(Remote.arrowDown, 2);
      await sofa.press(Remote.arrowUp);
      await sofa.press(Remote.arrowRight);
      await sofa.tour.settle(20);
      final cards = tester
          .widgetList<PauseChapterCard>(find.byType(PauseChapterCard))
          .map((card) => (card.chapter.number, card.chapter.name));
      expect(
        cards,
        containsAll([(null, 'Harbour'), (2, 'Part 2 of 3'), (7, 'Lights')]),
      );
    });
  });

  testWidgets(
    'an audiobook has the same Info, and its menus at their buttons',
    (tester) async {
      await TvSofa.run(tester, (sofa) async {
        final session =
            (tester.state(find.byType(Workspace)) as dynamic).session
                as LibrarySession;
        final book = Recording(names: const ['Harbour', 'Open sea'])
          ..chapterHere = 0
          ..playing = false;
        session.playRecording!(book);
        await sofa.tour.settle(20);
        await sofa.press(Remote.arrowUp);
        for (final name in ['Speed', 'Sleep timer']) {
          await sofa.press(Remote.select);
          await sofa.tour.settle();
          _standsAt(tester, name);
          await sofa.press(Remote.escape);
          await sofa.tour.settle();
          await sofa.press(Remote.arrowRight);
        }
        await sofa.press(Remote.arrowDown, 2);
        final told = find.byType(PauseFacts);
        expect(_heading(told, book.title), findsOneWidget);
        expect(
          find.descendant(of: told, matching: find.byType(SeatedCover)),
          findsNothing,
        );
        expect(_card('Book page'), findsNothing);
        expect(tester.takeException(), isNull);
      });
    },
  );

  for (final fromItsPage in [false, true]) {
    testWidgets(
      fromItsPage
          ? 'an audiobook opened on its page goes back to that page'
          : 'an audiobook leads to its page from Info',
      (tester) async {
        await TvSofa.run(tester, (sofa) async {
          final workspace = tester.state(find.byType(Workspace));
          final session = (workspace as dynamic).session as LibrarySession;
          final shelved = (await session.home).featured!;
          if (fromItsPage) {
            (workspace as dynamic).open(shelved);
            await sofa.tour.settle(20);
            expect(find.byType(BookDetails), findsOneWidget);
          }
          final book = Recording(names: const ['Harbour', 'Open sea'])
            ..shelved = shelved
            ..chapterHere = 0
            ..playing = true;
          session.playRecording!(book);
          await sofa.tour.settle(20);
          await sofa.press(Remote.arrowDown);
          await sofa.press(Remote.arrowDown, 2);
          expect(find.byType(PauseFacts), findsOneWidget);
          await sofa.press(Remote.arrowRight);
          expect(_lit(sofa), 'Book page');
          await sofa.press(Remote.select);
          await sofa.tour.settle(20);
          expect(find.byType(PauseView), findsNothing);
          expect(book.playing, isFalse);
          final pages = find.byType(BookDetails, skipOffstage: false);
          expect(tester.widget<BookDetails>(pages).book.id, shelved.id);
          expect(tester.takeException(), isNull);
        });
      },
    );
  }

  testWidgets('subtitles and sound open at their buttons, however many', (
    tester,
  ) async {
    final server = FilmServer();
    await PhoneTour.run(
      tester,
      (tour) async {
        final sofa = TvSofa(tour);
        final player = PretendPlayer(
          sounds: [track('0', null, 'en'), track('1', null, 'es')],
          subtitles: [
            for (var i = 0; i < 30; i++) track('$i', 'Reel $i', 'en'),
          ],
        );
        sofa.session.films.player = () => player;
        await tour.settle();
        playFilm(
          tour.context,
          sofa.session,
          VideoCard.fromJson(server.card('lamp')),
          (_) {},
        ).ignore();
        await tour.settle();
        player.becomes(FilmState.playing, at: const Duration(minutes: 2));
        await tour.settle(4);
        await player.chooseSubtitles('24');
        await sofa.press(Remote.select);
        await sofa.press(Remote.arrowUp);
        await sofa.press(Remote.select);
        await tour.settle();
        _standsAt(tester, 'Subtitles');
        expect(_lit(sofa), 'English · Reel 24');
        final lit = Couch(tester).place;
        expect(_menu(tester).contains(lit.center), isTrue);
        await sofa.press(Remote.arrowDown);
        await sofa.press(Remote.select);
        await tour.settle();
        expect(player.subtitle, '25');
        await sofa.press(Remote.arrowRight);
        await sofa.press(Remote.select);
        await tour.settle();
        _standsAt(tester, 'Sound');
      },
      screen: tvScreen,
      edges: FakeViewPadding.zero,
      tv: true,
      replies: server.replies,
    );
  });
}
