import 'dart:convert';

import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:wordperch_playground/reader/front/couch/book.dart';
import 'package:wordperch_playground/reader/front/couch/linked_cover.dart';
import 'package:wordperch_playground/reader/front/couch/poster.dart';
import 'package:wordperch_playground/ui/couch/standing.dart';

import 'support/couch.dart';
import 'support/front_library.dart';

const _cover = Key('flying cover');
const _frame = Duration(milliseconds: 40);
const _late = Duration(seconds: 12);
final asked = <String>[];

http.Response _json(Object value) => http.Response(
  jsonEncode(value),
  200,
  headers: {'content-type': 'application/json'},
);

Future<void> _library(
  WidgetTester tester,
  Future<void> Function(Couch couch) body, {
  bool slow = false,
}) {
  Map<String, Object?> pictured(Map<String, Object?> book) =>
      slow ? {...book, 'coverState': 'original'} : book;
  final books = [
    for (final book in FrontServer.shelf(12).map(pictured))
      <String, Object>{
        for (final MapEntry(:key, :value) in book.entries) key: ?value,
        'percent': book['progressPercent']!,
        'coverPath': slow ? '/covers/${book['id']}' : '',
      },
  ];
  return Couch.app(
    tester,
    body,
    replies: {
      'display/home': {
        'readerName': 'Reader',
        'notes': <Object>[],
        'canRead': true,
        'reading': [books.first],
        'books': books,
        'featured': books.first,
      },
      '*': (http.BaseRequest request) async {
        if (slow && request.url.path.contains('cover')) {
          asked.add(request.url.path);
          await Future<void>.delayed(_late);
          return null;
        }
        final path = request.url.path.split('/display/').last;
        if (path == 'search') {
          return _json({
            'query': request.url.queryParameters['query'],
            'books': [for (var i = 1; i <= 6; i++) FrontServer.book(i)],
            'authors': <Object>[],
            'series': <Object>[],
          });
        }
        if (RegExp(r'^books/(\d+)/detail$').firstMatch(path)
            case final found?) {
          return _json({
            'book': pictured(FrontServer.book(int.parse(found[1]!))),
            'canRead': true,
            'about': <String, Object>{},
            'sections': <Object>[],
            'contents': <Object>[],
          });
        }
        return null;
      },
    },
  );
}

Future<List<Rect>> _flight(
  WidgetTester tester,
  Future<void> Function() begin,
) async {
  await begin();
  final seen = <Rect>[];
  for (var i = 0; i < 20; i++) {
    await tester.pump(_frame);
    final flying = find.byKey(_cover);
    if (flying.evaluate().isNotEmpty) seen.add(tester.getRect(flying));
  }
  expect(find.byKey(_cover), findsNothing);
  return seen;
}

Future<void> _open(WidgetTester tester) =>
    tester.sendKeyEvent(Remote.select, platform: 'android');

Future<void> _close(WidgetTester tester) => tester.binding.handlePopRoute();

Future<void> _toSearchResult(Couch couch) async {
  await couch.back();
  await couch.along(Remote.arrowUp, 'Search');
  await couch.press(Remote.select);
  await couch.settle();
  await couch.press(Remote.select);
  await couch.press(Remote.arrowDown);
  await couch.press(Remote.arrowRight, 5);
  await couch.settle();
  await couch.press(Remote.arrowRight);
  await couch.press(Remote.arrowRight);
}

void _expectThereAndBack(List<Rect> out, List<Rect> home) {
  expect(out.length, greaterThan(4));
  expect(home.length, greaterThan(4));
  expect(out.last.height, greaterThan(out.first.height * 1.5));
  expect(home.last.height, lessThan(home.first.height / 1.5));
  expect((home.last.center - out.first.center).distance, lessThan(90));
}

void main() {
  testWidgets('a cover on Home travels to its book page and back', (
    tester,
  ) async {
    await _library(tester, (couch) async {
      await _toRow(couch);
      final (name, place) = (couch.focused, couch.place);
      final out = await _flight(tester, () => _open(tester));
      expect(find.byType(CouchBook), findsOneWidget);
      final home = await _flight(tester, () => _close(tester));
      _expectThereAndBack(out, home);
      await couch.settle();
      expect(couch.focused, name);
      expect(couch.place, place);
    });
  });

  testWidgets('a cover found by Search travels to its book page and back', (
    tester,
  ) async {
    await _library(tester, (couch) async {
      await _toSearchResult(couch);
      final (name, place) = (couch.focused, couch.place);
      final out = await _flight(tester, () => _open(tester));
      expect(find.byType(CouchBook), findsOneWidget);
      final home = await _flight(tester, () => _close(tester));
      _expectThereAndBack(out, home);
      await couch.settle();
      expect(couch.focused, name);
      expect(couch.place, place);
    });
  });

  for (final frames in const [2, 5, 8]) {
    testWidgets('Back after $frames frames turns the cover round and keeps the '
        'focus', (tester) async {
      await _library(tester, (couch) async {
        await _toRow(couch);
        final (name, place) = (couch.focused, couch.place);
        expect(
          (Offset.zero & const Size(1920, 1080))
              .inflate(1)
              .contains(place.topLeft),
          isTrue,
        );
        expect(
          (Offset.zero & const Size(1920, 1080))
              .inflate(1)
              .contains(place.bottomRight),
          isTrue,
        );
        await _open(tester);
        for (var i = 0; i < frames; i++) {
          await tester.pump(_frame);
        }
        final held = tester.getRect(find.byKey(_cover));
        final home = await _flight(tester, () => _close(tester));
        if (home.isNotEmpty) {
          expect(home.first.height, lessThanOrEqualTo(held.height + 1));
          expect(
            (home.first.center - held.center).distance,
            lessThan((held.center - place.center).distance * .45 + 12),
          );
        }
        await couch.settle();
        expect(find.byType(CouchBook), findsNothing);
        expect(couch.focused, name);
        expect(couch.place, place);
      });
    });
  }

  testWidgets(
    'covers that come late move nothing on the page and keep the focus',
    (tester) async {
      asked.clear();
      Future<void> read() async {
        for (var i = 0; i < 6; i++) {
          await tester.runAsync(
            () => Future<void>.delayed(const Duration(milliseconds: 25)),
          );
          await tester.pump(_frame);
        }
      }

      await _library(tester, slow: true, (couch) async {
        await _toRow(couch);
        await read();
        final (name, place) = (couch.focused, couch.place);
        expect(asked, isNotEmpty);
        await _open(tester);
        await couch.settle();
        expect(find.byType(CouchBook), findsOneWidget);
        final before = _words(tester);
        expect(before, isNotEmpty);
        await tester.pump(_late);
        await read();
        await couch.settle();
        expect(_words(tester), before);
        await couch.back();
        expect(find.byType(CouchBook), findsNothing);
        expect(couch.focused, name);
        expect(couch.place, place);
      });
    },
  );

  for (final wait in const [0, 1, 3]) {
    testWidgets('Select twice, $wait frames apart, opens the book once', (
      tester,
    ) async {
      await _library(tester, (couch) async {
        await _toRow(couch);
        final (name, place) = (couch.focused, couch.place);
        await _open(tester);
        for (var i = 0; i < wait; i++) {
          await tester.pump(_frame);
        }
        await _open(tester);
        await couch.settle();
        expect(find.byType(CouchBook, skipOffstage: false), findsOneWidget);
        await couch.back();
        expect(find.byType(CouchBook), findsNothing);
        expect(couch.focused, name);
        expect(couch.place, place);
      });
    });
  }

  testWidgets('Reduce Motion opens and closes the page without a flight', (
    tester,
  ) async {
    tester.platformDispatcher.accessibilityFeaturesTestValue =
        const FakeAccessibilityFeatures(disableAnimations: true);
    addTearDown(tester.platformDispatcher.clearAccessibilityFeaturesTestValue);
    await _library(tester, (couch) async {
      await _toRow(couch);
      final name = couch.focused;
      expect(await _flight(tester, () => _open(tester)), isEmpty);
      expect(find.byType(CouchBook), findsOneWidget);
      expect(await _flight(tester, () => _close(tester)), isEmpty);
      await couch.settle();
      expect(couch.focused, name);
    });
  });

  testWidgets('a page is copied only after its own cover has left it', (
    tester,
  ) async {
    await _library(tester, (couch) async {
      await _toRow(couch);
      await _open(tester);
      await tester.pump();
      final page = ModalRoute.of(
        tester.element(find.byType(CouchBook, skipOffstage: false)),
      )!;
      expect(page.allowSnapshotting, isFalse);
      await tester.pump(_frame);
      await tester.pump(_frame);
      expect(page.allowSnapshotting, isTrue);
      await couch.settle();
      await _close(tester);
      await tester.pump();
      expect(find.byKey(_cover), findsNothing);
      expect(page.allowSnapshotting, isFalse);
      await tester.pump(_frame);
      await tester.pump(_frame);
      expect(find.byKey(_cover), findsOneWidget);
      expect(page.allowSnapshotting, isTrue);
      await couch.settle();
    });
  });

  testWidgets('a page opened from a button has no cover flying to it', (
    tester,
  ) async {
    await _library(tester, (couch) async {
      await _toRow(couch);
      await couch.press(Remote.arrowUp, 4);
      final cover = tester
          .widgetList<LinkedCover>(find.byType(LinkedCover))
          .first;
      final page = Navigator.of(tester.element(find.byType(LinkedCover).first));
      expect(
        await _flight(tester, () async {
          page
              .push(
                PageRouteBuilder<void>(
                  pageBuilder: (_, _, _) => Center(
                    child: LinkedCover.opened(
                      cover.session,
                      cover.book,
                      corner: 0,
                      child: const SizedBox(width: 480, height: 720),
                    ),
                  ),
                ),
              )
              .ignore();
        }),
        isEmpty,
      );
    });
  });
}

List<(String?, Rect)> _words(WidgetTester tester) => [
  for (final word
      in find
          .descendant(of: find.byType(CouchBook), matching: find.byType(Text))
          .evaluate())
    ((word.widget as Text).data, tester.getRect(find.byWidget(word.widget))),
];

bool _onCover() => find
    .byWidgetPredicate((w) => w is Standing && w.focused)
    .evaluate()
    .any(
      (standing) => find
          .descendant(
            of: find.byElementPredicate((e) => e == standing),
            matching: find.byType(Poster),
          )
          .evaluate()
          .isNotEmpty,
    );

Future<void> _toRow(Couch couch) async {
  for (var i = 0; i < 12 && !_onCover(); i++) {
    await couch.press(Remote.arrowDown);
  }
  await couch.press(Remote.arrowRight);
  await couch.settle();
  expect(_onCover(), isTrue, reason: '${couch.lit}');
}
