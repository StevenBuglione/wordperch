import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/offline/notes.dart';
import 'package:wordperch_playground/reader/front/link_again.dart';
import 'package:wordperch_playground/reader/linked_libraries.dart';
import 'package:wordperch_playground/studio/library.dart';

import 'queue_fixture.dart';
import 'support/front_library.dart';
import 'support/phone_tour.dart';

const _sizes = [
  ('phone', Size(402, 874), 1.0),
  ('phone with large text', Size(402, 874), 2.0),
  ('phone on its side', Size(874, 402), 1.0),
  ('tablet', Size(834, 1194), 1.0),
  ('web', Size(1440, 900), 1.0),
];

final _tide = {...FrontServer.book(1), 'coverPath': '/x'};
final _found = {
  'featured': _tide,
  'reading': [_tide],
  'books': [_tide],
  'shelves': <Object>[],
};
final _unlinked = {
  ..._found,
  'linkAgain': ['North'],
};

http.Response _json(Object body) => http.Response(jsonEncode(body), 200);

Object _libraries(String state) => {
  'libraries': [
    {
      'id': 'north',
      'name': 'North',
      'state': state,
      'account': 'Noor',
      'linkedAt': 1798113600,
      'credential': 'API key',
    },
  ],
};

Future<void> _picture(PhoneTour tour, String name) async {
  if (Platform.environment['HOME_PICTURES'] case final folder?) {
    await tour.loadPictures();
    await tour.photograph('$folder/${name.replaceAll(' ', '-')}.png');
  }
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final (name, screen, scale) in _sizes) {
    testWidgets('$name names the library to reconnect above the books', (
      tester,
    ) async {
      var state = 'needs_relink';
      final server = FrontServer(const [], home: _unlinked);
      await PhoneTour.run(
        tester,
        screen: screen,
        textScale: scale,
        browser: name == 'web',
        replies: {
          'GET me/libraries': () => _json(_libraries(state)),
          'PUT me/libraries/north': () {
            state = 'linked';
            server.home = _found;
            return _json(_libraries(state));
          },
          'GET me/credentials': () =>
              _json({'credentials': <Object>[], 'slots': <Object>[]}),
          '*': server.call,
        },
        (tour) async {
          await tour.settle();
          final line = find.text('North is disconnected');
          expect(line.hitTestable(), findsOneWidget);
          expect(find.text('Tide 1', skipOffstage: false), findsWidgets);
          expect(tester.takeException(), isNull);
          await _picture(tour, 'link-again-$name');

          await tester.tap(find.text('Reconnect').hitTestable());
          await tour.settle();
          expect(find.byType(LibraryAccounts), findsOneWidget);
          await tester.tap(find.text('Reconnect this library').hitTestable());
          await tour.settle();
          await tester.enterText(find.byType(TextField), 'a new library key');
          await tour.settle();
          await tester.tap(find.widgetWithText(FilledButton, 'Connect'));
          await tour.settle();
          expect(find.byType(LibraryAccounts), findsNothing);
          expect(line, findsNothing);
          expect(find.text('Tide 1', skipOffstage: false), findsWidgets);
        },
      );
    });
  }

  testWidgets('a new key sends what waited for it at once', (tester) async {
    var linked = false;
    final server = FrontServer(const [], home: _unlinked), tried = <bool>[];
    final queue = NoteQueue(MemoryStore(), 'noor', () async => true, (
      note,
    ) async {
      tried.add(linked);
      if (linked) return {...note, 'revision': 1};
      throw const ApiFailure(
        401,
        'upstream_key_rejected',
        wait: Duration(minutes: 15),
      );
    });
    addTearDown(queue.dispose);
    await queue.add('harbor', const {
      'id': 'n',
      'href': 'a',
      'start': 1,
      'end': 5,
      'quote': 'lamp',
      'body': 'Who left it burning?',
    });
    await PhoneTour.run(
      tester,
      screen: const Size(402, 874),
      replies: {
        'GET me/libraries': () =>
            _json(_libraries(linked ? 'linked' : 'needs_relink')),
        'PUT me/libraries/north': () {
          linked = true;
          server.home = _found;
          return _json(_libraries('linked'));
        },
        'GET me/credentials': () =>
            _json({'credentials': <Object>[], 'slots': <Object>[]}),
        '*': server.call,
      },
      (tour) async {
        tour.session.notes.queue = queue..sync();
        await tour.settle();
        expect(tried, [false]);
        await tester.tap(find.text('Reconnect').hitTestable());
        await tour.settle();
        await tester.tap(find.text('Reconnect this library').hitTestable());
        await tour.settle();
        await tester.enterText(find.byType(TextField), 'a new library key');
        await tour.settle();
        await tester.tap(find.widgetWithText(FilledButton, 'Connect'));
        await tour.settle();
        expect(tried, [false, true]);
        expect(queue.waiting, isEmpty);
      },
    );
  });

  testWidgets('the TV sends the reader to their phone and keeps its books', (
    tester,
  ) async {
    final server = FrontServer(const [], home: _unlinked);
    final books = StudioLibrary('catalogue').books;
    final reading = {
      ...books.first,
      'progressPercent': 41,
      'status': 'reading',
    };
    final onTv = {
      'readerName': 'Noor',
      'canRead': true,
      'notes': <Object>[],
      'featured': reading,
      'reading': [reading],
      'books': books,
      'shelves': <Object>[],
      'linkAgain': ['North'],
    };
    await PhoneTour.run(
      tester,
      screen: const Size(1920, 1080),
      tv: true,
      edges: FakeViewPadding.zero,
      replies: {'display/home': onTv, '*': server.call},
      (tour) async {
        await tour.settle();
        await _picture(tour, 'link-again-tv');
        expect(
          find
              .text('North is disconnected. Reconnect on your phone.')
              .hitTestable(),
          findsOneWidget,
        );
        expect(find.text('Reconnect'), findsNothing);
        expect(find.byType(LinkAgainLine), findsNothing);
        expect(find.text('${reading['title']}').hitTestable(), findsWidgets);
      },
    );
  });

  testWidgets('Home says nothing while every library accepts its key', (
    tester,
  ) async {
    final server = FrontServer(const [], home: _found);
    await PhoneTour.run(
      tester,
      screen: const Size(402, 874),
      replies: {'*': server.call},
      (tour) async {
        await tour.settle();
        expect(find.byType(LinkAgainLine), findsNothing);
      },
    );
  });
}
