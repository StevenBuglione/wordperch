import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/front/found_row.dart';
import 'package:wordperch_playground/reader/search/find_field.dart';
import 'package:wordperch_playground/reader/search/library_find.dart';
import 'package:wordperch_playground/reader/watch/phone_cards.dart';
import 'package:wordperch_playground/reader/watch/phone_film.dart';
import 'package:wordperch_playground/reader/wide/find_field.dart' as wide;

import 'support/couch.dart';
import 'support/films.dart';
import 'support/phone_tour.dart';

const _phone = Size(402, 874), _tv = Size(1920, 1080);

void _visit(
  String name,
  Future<void> Function(PhoneTour tour, FilmServer server) body, {
  Size screen = _phone,
  FilmServer Function()? made,
}) => testWidgets(name, (tester) async {
  final server = made?.call() ?? FilmServer();
  final tv = screen == _tv;
  await PhoneTour.run(
    tester,
    (tour) async {
      await tour.settle();
      await body(tour, server);
    },
    screen: screen,
    edges: tv ? FakeViewPadding.zero : null,
    tv: tv,
    replies: server.replies,
  );
});

FilmServer _none() => FilmServer(films: false, series: false)..places.clear();

Future<void> _type(PhoneTour tour, Type field, String words) async {
  await tour.tester.enterText(
    find
        .descendant(of: find.byType(field), matching: find.byType(EditableText))
        .hitTestable(),
    words,
  );
  await tour.tester.pump(LibraryFind.rests);
  await tour.settle(20);
}

Future<void> _reach(PhoneTour tour, Finder what) async {
  await Scrollable.ensureVisible(tour.tester.element(what), alignment: .5);
  await tour.settle();
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  _visit('the phone finds films and series on Library', (tour, server) async {
    await tour.tap('Library');
    await _type(tour, FindField, 'brass');
    expect(find.bySemanticsLabel('The Brass Hour, TV Series · 2023'), findsOne);
    await _type(tour, FindField, 'lamp');
    expect(server.sought, ['brass', 'lamp']);
    await tour.tap('The Lamp Room, Film · 2019');
    expect(find.byType(PhoneFilm), findsOneWidget);
  });

  for (final screen in const [_phone, Size(1440, 900)]) {
    _visit(
      'a server without films shows and asks nothing of them at $screen',
      screen: screen,
      made: _none,
      (tour, server) async {
        await tour.visit(['library']);
        await tour.settle(20);
        expect(find.text('Films & Series'), findsNothing);
        await _type(
          tour,
          screen == _phone ? FindField : wide.FindField,
          'lamp',
        );
        expect(find.textContaining('Film · '), findsNothing);
        expect(server.sought, isEmpty);
      },
    );
  }

  for (final screen in const [
    Size(834, 1194),
    Size(1194, 834),
    Size(1440, 900),
    Size(1920, 1080.5),
  ]) {
    _visit('films have a pill of their own at $screen', screen: screen, (
      tour,
      server,
    ) async {
      final tester = tour.tester;
      await tour.visit(['library']);
      await tour.settle(20);
      await tour.tap('Films & Series');
      await tour.settle(20);
      expect(find.byType(PhonePoster), findsNWidgets(9));
      final first = tester.getRect(find.byType(PhonePoster).first);
      expect(first.width / first.height, closeTo(2 / 3, .01));
      expect(first.width, lessThan(200));
      await _type(tour, wide.FindField, 'tide');
      expect(server.sought, ['tide']);
      expect(find.bySemanticsLabel('Tide, Film · 2022'), findsOneWidget);
      await tester.testTextInput.receiveAction(TextInputAction.search);
      await tour.settle(20);
      expect(find.byType(PhoneFilm), findsOneWidget);
    });
  }

  for (final screen in const [
    _phone,
    Size(834, 1194),
    Size(1194, 834),
    Size(1440, 900),
  ]) {
    _visit('Search shows films and series of their own at $screen', (
      tour,
      server,
    ) async {
      final wide = screen != _phone;
      await tour.visit(['search', 't']);
      await tour.settle(20);
      expect(server.sought, ['t']);
      expect(find.text('Films & Series'), wide ? findsOneWidget : findsNothing);
      expect(find.byType(FoundRow), findsNWidgets(5));
      if (wide) {
        final title = tour.tester.getRect(find.text('Films & Series'));
        final row = tour.tester.getRect(find.byType(FoundRow).first);
        expect(row.top, greaterThan(title.bottom));
        expect(title.left, inInclusiveRange(row.left, row.left + 40));
      }
      final more = find.text('Show all 7');
      await _reach(tour, more);
      await tour.tester.tap(more);
      await tour.settle();
      expect(find.byType(FoundRow), findsNWidgets(7));
      await _reach(tour, find.byType(FoundRow).first);
      await tour.tester.tap(find.byType(FoundRow).first);
      await tour.settle(20);
      expect(find.byType(PhoneFilm), findsOneWidget);
    }, screen: screen);

    _visit(
      'Search says nothing of films where there are none at $screen',
      (tour, server) async {
        await tour.visit(['search', 't']);
        await tour.settle(20);
        expect(server.sought, isEmpty);
        expect(find.byType(FoundRow), findsNothing);
        expect(find.text('Films & Series'), findsNothing);
      },
      screen: screen,
      made: _none,
    );
  }

  _visit('only a film matching is an answer too', (tour, server) async {
    await tour.visit(['search', 'nine doors']);
    await tour.settle(20);
    expect(find.bySemanticsLabel('Nine Doors, Film · 2024'), findsOneWidget);
    expect(find.textContaining('No matches'), findsNothing);
  }, screen: const Size(1440, 900));

  _visit('the TV finds films on Search', screen: _tv, (tour, server) async {
    await tour.visit(['search', 'lamp']);
    await tour.settle(20);
    expect(server.sought.last, 'lamp');
    expect(find.text('Film · 2019'), findsOneWidget);
    expect(find.text('Films & Series'), findsOneWidget);
  });

  _visit('another pill brings the books back', screen: const Size(1440, 900), (
    tour,
    server,
  ) async {
    await tour.visit(['library']);
    await tour.settle(20);
    await tour.tap('Films & Series');
    await tour.settle(20);
    expect(find.text('Search films and series'), findsOneWidget);
    await tour.tapStarting('All');
    await tour.settle(20);
    expect(find.byType(PhonePoster), findsNothing);
    expect(find.text('Search your library'), findsOneWidget);
  });

  _visit('the TV finds films on Library', screen: _tv, (tour, server) async {
    final couch = Couch(tour.tester);
    await couch.back();
    await couch.along(LogicalKeyboardKey.arrowDown, 'Library');
    await couch.press(LogicalKeyboardKey.select);
    await tour.settle();
    await couch.press(LogicalKeyboardKey.arrowUp);
    await couch.press(LogicalKeyboardKey.select);
    await tour.settle();
    await couch.press(LogicalKeyboardKey.select);
    await tour.settle(20);
    expect(server.sought.last, 'a');
    expect(find.text('Film · 2017'), findsOneWidget);
    expect(find.text('Films & Series'), findsOneWidget);
  });
}
