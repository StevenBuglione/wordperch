import 'dart:convert';

import 'package:cupertino_ui/cupertino_ui.dart' show CupertinoAlertDialog;
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/domain/cover_shape.dart';
import 'package:wordperch_playground/reader/details.dart';
import 'package:wordperch_playground/reader/held_bar.dart';
import 'package:wordperch_playground/reader/held_card.dart';
import 'package:wordperch_playground/reader/held_row.dart';
import 'package:wordperch_playground/reader/library_session.dart';
import 'package:wordperch_playground/reader/listening/heard_book.dart';
import 'package:wordperch_playground/reader/listening/heard_cover.dart';
import 'package:wordperch_playground/reader/listening/heard_page.dart';
import 'package:wordperch_playground/reader/listening_controls.dart';
import 'package:wordperch_playground/reader/mini_player.dart';
import 'package:wordperch_playground/reader/remote_screen.dart';
import 'package:wordperch_playground/reader/workspace.dart';

import 'support/evening.dart';
import 'support/phone_tour.dart';
import 'support/recording.dart';

LibrarySession sessionOf(WidgetTester tester) =>
    (tester.state(find.byType(Workspace)) as dynamic).session as LibrarySession;

void main() {
  setUpAll(PhoneTour.loadFonts);

  final bar = find.byType(MiniPlayer).hitTestable();

  Future<void> opened(
    WidgetTester tester,
    Recording book,
    Future<void> Function(PhoneTour tour, LibrarySession session) body, {
    bool home = false,
    Map<String, Object> replies = const {},
  }) => evening(tester, replies: replies, (evening) async {
    final tour = evening.tour;
    await tester.binding.handlePopRoute();
    await tour.settle(20);
    if (!home) await tour.tap('Library');
    await tour.settle(24);
    final session = sessionOf(tester);
    session.playRecording!(book);
    await tour.settle(24);
    expect(find.byType(HeardPage), findsOneWidget);
    await body(tour, session);
  });

  Future<void> leave(PhoneTour tour) async {
    await tour.tester.binding.handlePopRoute();
    await tour.settle(24);
    expect(find.byType(HeardPage), findsNothing);
  }

  Recording named() =>
      Recording(
          names: const ['Harbour', 'Open sea'],
          leftInBook: const Duration(hours: 2),
        )
        ..chapterHere = 1
        ..playing = true;

  testWidgets('a recording plays on in the bar and opens from it', (tester) {
    final book = named();
    return opened(tester, book, (tour, session) async {
      expect(session.heard.value, book);
      await leave(tour);
      expect(bar, findsOneWidget);
      expect(book.playing, isTrue);
      expect(book.saves, greaterThan(0));
      expect(session.heard.value, book);

      final cover = tester.getSize(
        find.descendant(of: bar, matching: find.byType(HeardCover)).first,
      );
      expect(cover.height, 35);
      expect(find.bySemanticsLabel('Previous sentence'), findsNothing);
      expect(find.bySemanticsLabel('Next sentence'), findsNothing);
      await tester.tap(find.bySemanticsLabel('Forward 30 seconds').first);
      expect(book.asked, [1]);

      await tester.tapAt(tester.getCenter(bar).translate(-20, 0));
      await tour.settle(30);
      expect(find.byType(HeardPage), findsOneWidget);
      expect(book.gone, isFalse);
      await leave(tour);
      expect(bar, findsOneWidget);
    });
  });

  testWidgets('closing a recording ends it and leaves no bar', (tester) {
    final book = named();
    return opened(tester, book, (tour, session) async {
      tester.widget<HeardPage>(find.byType(HeardPage)).close();
      await tour.settle(30);
      expect(find.byType(HeardPage), findsNothing);
      expect(find.byType(MiniPlayer), findsNothing);
      expect(book.playing, isFalse);
      expect(book.gone, isTrue);
      expect(session.heard.value, isNull);
    });
  });

  testWidgets('another recording takes the place of the first', (tester) {
    final first = named(), again = named();
    return opened(tester, first, (tour, session) async {
      await leave(tour);
      session.playRecording!(again);
      await tour.settle(30);
      expect(again.gone, isTrue);
      expect(first.gone, isFalse);
      expect(session.heard.value, first);
      await leave(tour);
      session.readBook!(await session.home.then((home) => home.featured!));
      await tour.settle(30);
      expect(first.gone, isTrue);
      expect(session.heard.value, isNull);
    });
  });

  Future<void> hold(PhoneTour tour) async {
    final finger = await tour.tester.startGesture(
      tour.tester
          .getCenter(find.byType(HeldBar).hitTestable().first)
          .translate(-20, 0),
    );
    await tour.tester.pump(const Duration(milliseconds: 520));
    await tour.settle(6);
    await finger.up();
    await tour.settle(12);
  }

  testWidgets('holding the bar offers only what a recording can do', (tester) {
    final book = named();
    return opened(tester, book, (tour, _) async {
      await leave(tour);
      await hold(tour);
      expect(find.byType(HeldCard), findsOneWidget);
      expect(find.byType(HeldRow), findsOneWidget);
      expect(find.textContaining('18 min left'), findsWidgets);
    });
  });

  testWidgets('with a TV on, the bar of a recording still offers it', (tester) {
    final book = named();
    return opened(
      tester,
      book,
      replies: {
        'GET devices/now': () => http.Response(
          jsonEncode({
            'version': 'v-1',
            'devices': [
              {
                'deviceId': 'den',
                'device': 'Den TV',
                'live': true,
                'mode': 'focus',
                'bookId': '1',
                'title': 'Salt Roads',
                'playing': true,
                'can': ['open', 'show', 'key'],
              },
            ],
          }),
          200,
          headers: {'content-type': 'application/json'},
        ),
      },
      (tour, session) async {
        book.shelved = CatalogBook.fromJson({
          'id': '1',
          'title': 'Salt Roads',
          'library': '1',
        });
        await leave(tour);
        await hold(tour);
        final card = find.byType(HeldCard);
        for (final name in ['With your TV', 'Contents', 'About the book']) {
          expect(
            find.descendant(of: card, matching: find.text(name)),
            findsOneWidget,
            reason: name,
          );
        }
        for (final name in ['Focus', 'Page', 'Bookmark this place']) {
          expect(
            find.descendant(of: card, matching: find.text(name)),
            findsNothing,
            reason: name,
          );
        }
        await tester.tap(find.text('About the book'));
        await tour.settle(12);
        expect(find.byType(BookDetails), findsOneWidget);
        await tour.tap('Back');
        await hold(tour);
        await tester.tap(find.text('With your TV').last);
        await tour.settle(20);
        expect(find.byType(RemoteScreen), findsOneWidget);
        expect(book.playing, isTrue);
      },
    );
  });

  testWidgets('back closes the card and stays in the app', (tester) {
    final book = named();
    return opened(tester, book, home: true, (tour, session) async {
      await leave(tour);
      RoutePopDisposition back() => ModalRoute.of(
        tester.element(find.byType(HeldBar).first),
      )!.popDisposition;
      expect(back(), isNot(RoutePopDisposition.doNotPop));
      await hold(tour);
      expect(find.byType(HeldCard), findsOneWidget);
      expect(back(), RoutePopDisposition.doNotPop);
      await tester.binding.handlePopRoute();
      await tour.settle(12);
      expect(find.byType(HeldCard), findsNothing);
      expect(back(), isNot(RoutePopDisposition.doNotPop));
    });
  });

  testWidgets('a recording in one piece has nothing to hold for', (tester) {
    final book = Recording(leftInBook: const Duration(hours: 2))
      ..playing = true;
    return opened(tester, book, (tour, _) async {
      await leave(tour);
      await hold(tour);
      expect(find.byType(HeldCard), findsNothing);
    });
  });

  testWidgets('a further place is asked for on the page', (tester) {
    final book = named();
    return opened(tester, book, (tour, _) async {
      book.furtherOn('Kitchen iPad');
      await tour.settle(12);
      expect(
        find.text('Kitchen iPad is further on in this book.'),
        findsOneWidget,
      );
      expect(find.byType(CupertinoAlertDialog), findsOneWidget);
      expect(book.playing, isFalse);
      await tester.tap(find.text('Go there'));
      await tour.settle(12);
      expect(book.asked, ['there']);
      expect(book.playing, isTrue);

      book.furtherOn(null);
      await tour.settle(12);
      expect(
        find.text('Another device is further on in this book.'),
        findsOneWidget,
      );
      await tester.tap(find.text('Stay here'));
      await tour.settle(12);
      expect(book.asked, ['there', 'here']);
      expect(book.playing, isTrue);
    });
  });

  testWidgets('the bar keeps the place that is playing', (tester) {
    final book = named();
    return opened(tester, book, (tour, _) async {
      await leave(tour);
      book.furtherOn('Kitchen iPad');
      await tour.settle(12);
      expect(find.byType(AlertDialog), findsNothing);
      expect(book.asked, ['here']);
      expect(book.playing, isTrue);
    });
  });

  testWidgets('the bar opens the page to ask when the book was started again', (
    tester,
  ) {
    final book = named();
    return opened(tester, book, (tour, _) async {
      await leave(tour);
      book.furtherOn('Kitchen iPad', begun: true);
      await tour.settle(30);
      expect(book.asked, isEmpty);
      expect(book.playing, isFalse);
      expect(find.textContaining('was started again'), findsOneWidget);
      await tester.tap(find.text('Go to the new place'));
      await tour.settle(12);
      expect(book.asked, ['there']);
      expect(book.playing, isTrue);
    });
  });

  testWidgets('a protected recording says why and offers no player', (tester) {
    final book = named()..refusal = HeardRefusal.protected;
    return opened(tester, book, (tour, _) async {
      expect(
        find.text(
          'This audiobook is copy-protected, so it can’t be played here.',
        ),
        findsOneWidget,
      );
      expect(find.byType(ListeningControls), findsNothing);
      expect(find.textContaining('left in the book'), findsNothing);
      expect(find.bySemanticsLabel('More'), findsNothing);
      expect(find.bySemanticsLabel('Chapters'), findsNothing);
      await leave(tour);
      expect(find.byType(MiniPlayer), findsNothing);
      expect(book.gone, isTrue);
    });
  });

  test('only a cover wider than any book stands as a record', () {
    expect(CoverShape.record(1), isTrue);
    expect(CoverShape.record(.8), isFalse);
    expect(CoverShape.standing(1, const Size(35, 35)), const Size(35, 35));
  });
}
