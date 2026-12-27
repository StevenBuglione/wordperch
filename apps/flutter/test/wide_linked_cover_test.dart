import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/artwork.dart';
import 'package:wordperch_playground/reader/front/search_found.dart';
import 'package:wordperch_playground/reader/front/seated_cover.dart';
import 'package:wordperch_playground/reader/wide/book_page.dart';
import 'package:wordperch_playground/reader/wide/library.dart';

import 'support/phone_tour.dart';

const _found = {
  'library': ('tides', 'A World of Tides'),
  'search': ('river', 'The River Gate'),
};

bool _shows(Widget it, String title) => switch (it) {
  BookCover(:final book) => book.title == title,
  SeatedCover(:final book) => book.title == title,
  _ => false,
};

Finder _within(Type page, String title) => find
    .descendant(
      of: find.byType(page),
      matching: find.byWidgetPredicate((it) => _shows(it, title)),
    )
    .first;

Finder _result(String page) =>
    _within(page == 'library' ? WideLibrary : SearchFound, _found[page]!.$2);

Future<List<Rect>> _flight(PhoneTour tour, String title) async {
  final seen = <Rect>[];
  for (var i = 0; i < 40; i++) {
    await tour.tester.pump(const Duration(milliseconds: 25));
    final flying = find.byElementPredicate(
      (it) =>
          _shows(it.widget, title) &&
          it.findAncestorWidgetOfExactType<Scaffold>() == null,
    );
    if (flying.evaluate().isNotEmpty) {
      seen.add(tour.tester.getRect(flying.first));
    }
  }
  return seen;
}

Future<void> _seek(PhoneTour tour, String page) async {
  await tour.visit([page]);
  await tour.settle(20);
  if (page == 'library') {
    await tour.tester.sendKeyEvent(LogicalKeyboardKey.slash);
  } else {
    await tour.tester.tap(find.byType(TextField).hitTestable().first);
  }
  await tour.settle();
  tour.tester.testTextInput.enterText(_found[page]!.$1);
  await tour.settle(30);
}

Future<Object?> _late(http.BaseRequest request) async {
  if (request.url.path.endsWith('/detail')) {
    await Future<void>.delayed(const Duration(milliseconds: 600));
  }
  return null;
}

void _expectThereAndBack(List<Rect> out, List<Rect> home, Rect cover) {
  expect(out.length, greaterThan(4));
  expect(home.length, greaterThan(4));
  expect(out.last.height, greaterThan(cover.height * 1.5));
  expect(home.last.height, lessThan(home.first.height / 1.5));
  expect((home.last.center - cover.center).distance, lessThan(40));
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final window in const [Size(834, 1194), Size(1440, 900)]) {
    for (final page in _found.keys) {
      for (final still in const [false, true]) {
        final way = still ? 'stays put with Reduce Motion' : 'travels';
        testWidgets('a cover found in $page $way at $window', (tester) async {
          tester.platformDispatcher.accessibilityFeaturesTestValue =
              FakeAccessibilityFeatures(disableAnimations: still);
          addTearDown(
            tester.platformDispatcher.clearAccessibilityFeaturesTestValue,
          );
          await PhoneTour.run(tester, screen: window, replies: {'*': _late}, (
            tour,
          ) async {
            await _seek(tour, page);
            final title = _found[page]!.$2;
            final cover = tester.getRect(_result(page));
            await tester.tap(_result(page));
            final out = await _flight(tour, title);
            expect(find.byType(WideBookPage), findsOneWidget);
            if (!still) {
              final end = tester.getRect(_within(WideBookPage, title));
              expect((out.last.topLeft - end.topLeft).distance, lessThan(3));
            }
            await tester.binding.handlePopRoute();
            final home = await _flight(tour, title);
            await tour.settle();
            expect(tester.getRect(_result(page)), cover);
            if (still) {
              expect([...out, ...home], isEmpty);
            } else {
              _expectThereAndBack(out, home, cover);
            }
          });
        });
      }
    }
  }
}
