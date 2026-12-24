import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/domain/book_outline.dart';
import 'package:wordperch_playground/domain/drop_split.dart';
import 'package:wordperch_playground/reader/contents/sheet.dart';
import 'package:wordperch_playground/reader/corners/room.dart';
import 'package:wordperch_playground/reader/corners/title.dart';
import 'package:wordperch_playground/reader/corners/view_button.dart';
import 'package:wordperch_playground/reader/focus/surroundings.dart';
import 'package:wordperch_playground/reader/focus/word.dart';
import 'package:wordperch_playground/reader/listening_controls.dart';
import 'package:wordperch_playground/reader/reading_page.dart';

import 'support/phone_tour.dart';

const _upright = Size(402, 874);
const _phones = [
  (_upright, FakeViewPadding(top: 59, bottom: 34)),
  (Size(440, 956), FakeViewPadding(top: 62, bottom: 34)),
  (Size(360, 740), FakeViewPadding(top: 32, bottom: 16)),
  (Size(375, 667), FakeViewPadding(top: 20)),
];
const _chapter = 'Chapter 1, The crossing';

Future<void> _focus(
  WidgetTester tester,
  Future<void> Function(PhoneTour tour) body, {
  Size screen = _upright,
  FakeViewPadding? edges,
  double scale = 1,
}) => PhoneTour.run(
  tester,
  screen: screen,
  edges: edges,
  textScale: scale,
  settings: {'reader.way': 'focus'},
  (tour) async {
    final book = await tour.session.catalog.book('test');
    await tour.show(ReadingPage(tour.session, book, null));
    await tour.settle(60);
    await body(tour);
  },
);

Finder _in(Type owner, String words) =>
    find.descendant(of: find.byType(owner), matching: find.text(words));

Rect _word(WidgetTester tester) => tester.getRect(find.byType(FocusWord));

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final (screen, edges) in _phones) {
    testWidgets('The title stays put from Focus to Listen on $screen', (
      tester,
    ) async {
      await _focus(tester, screen: screen, edges: edges, (tour) async {
        final title = tester.getRect(_in(BookAndChapter, 'The River Gate'));
        final chapter = tester.getRect(_in(BookAndChapter, _chapter));
        final home = CornerRoom.of(
          tester.element(find.byType(ViewButton)),
        ).view.center;
        await tester.tapAt(home);
        await tour.settle(40);
        await tester.tapAt(DropSplit.middle(home, 2, 1));
        await tour.settle(80);
        final heard = tester.getRect(_in(ListeningControls, 'The River Gate'));
        final named = tester.getRect(_in(ListeningControls, _chapter));
        expect(title.left, closeTo(heard.left, .1));
        expect(title.top, closeTo(heard.top, .6));
        expect(title.height, heard.height);
        expect(chapter.top, closeTo(named.top, .6));
        expect(chapter.height, named.height);
      });
    });

    for (final scale in [1.0, 1.35, 2.0, 3.1]) {
      testWidgets('The title clears the word and the buttons on $screen at '
          '$scale', (tester) async {
        await _focus(tester, screen: screen, edges: edges, scale: scale, (
          tour,
        ) async {
          final title = tester.getRect(_in(BookAndChapter, 'The River Gate'));
          final chapter = tester.getRect(_in(BookAndChapter, _chapter));
          final room = CornerRoom.of(tester.element(find.byType(ViewButton)));
          expect(title.top, greaterThan(_word(tester).bottom));
          expect(chapter.top, greaterThanOrEqualTo(title.bottom - .1));
          expect(chapter.bottom, lessThan(room.view.top));
        });
      });
    }
  }

  testWidgets('A long title takes two lines and a long chapter one', (
    tester,
  ) async {
    await _focus(tester, (tour) async {
      final context = tester.element(find.byType(BookAndChapter));
      final room = CornerRoom.of(context);
      final around = MediaQuery.of(context);
      final foot = _word(tester).bottom;
      final places = <TitlePlace>[];
      await tour.show(
        Column(
          children: [
            for (final scale in [1.0, 2.0, 3.1])
              MediaQuery(
                data: around.copyWith(textScaler: TextScaler.linear(scale)),
                child: Builder(
                  builder: (context) {
                    places.add(
                      TitlePlace.of(
                        context,
                        'The Extraordinary and Entirely True Voyage of the '
                            'River Gate to the Far Bank and Back Again',
                        'Chapter 4, What the Pilot Knew and Never Said to '
                            'Anyone',
                        wordFoot: foot,
                      ),
                    );
                    return const SizedBox.shrink();
                  },
                ),
              ),
          ],
        ),
      );
      expect(places.first.lines, 2);
      for (final place in places) {
        expect(place.lines, lessThanOrEqualTo(2));
        expect(place.box.top, greaterThan(foot));
        expect(place.box.bottom, lessThan(room.view.top));
      }
    });
  });

  testWidgets('Touching the title opens Contents', (tester) async {
    await _focus(tester, (tour) async {
      await tester.tap(_in(BookAndChapter, 'The River Gate'));
      await tour.settle(60);
      expect(find.byType(ContentsSheet), findsOne);
    });
  });

  testWidgets('Nothing of the title shows while words run, and the word stays '
      'where it was', (tester) async {
    await _focus(tester, (tour) async {
      final before = _word(tester).center.dy;
      await tester.tapAt(const Offset(201, 300));
      await tour.settle(20);
      final shown = tester
          .widgetList<Opacity>(
            find.ancestor(
              of: _in(BookAndChapter, 'The River Gate'),
              matching: find.byType(Opacity),
            ),
          )
          .fold(1.0, (seen, widget) => seen * widget.opacity);
      expect(shown, 0);
      expect(_word(tester).center.dy, before);
      await tester.tapAt(const Offset(201, 300));
      await tour.settle(40);
      expect(_word(tester).center.dy, before);
      final around = tester.widget<WordSurroundings>(
        find.byType(WordSurroundings),
      );
      final title = tester.getRect(_in(BookAndChapter, 'The River Gate'));
      expect(around.bottom + 59, lessThanOrEqualTo(title.top));
    });
  });

  testWidgets('A screen reader hears the book and chapter when Focus stops', (
    tester,
  ) async {
    final handle = tester.ensureSemantics();
    await _focus(tester, (tour) async {
      tester.platformDispatcher.accessibilityFeaturesTestValue =
          const FakeAccessibilityFeatures(accessibleNavigation: true);
      addTearDown(
        tester.platformDispatcher.clearAccessibilityFeaturesTestValue,
      );
      await tour.settle(20);
      final said = <String>[];
      tester.binding.defaultBinaryMessenger.setMockDecodedMessageHandler(
        SystemChannels.accessibility,
        (message) async {
          if (message case {
            'type': 'announce',
            'data': {'message': final String words},
          }) {
            said.add(words);
          }
          return null;
        },
      );
      final play = find.semantics.byLabel('Play');
      tester.semantics.tap(play);
      await tour.settle(20);
      expect(said, isEmpty);
      tester.semantics.tap(find.semantics.byLabel('Pause'));
      await tour.settle(20);
      expect(said.first, 'The River Gate, $_chapter');
      expect(
        find.semantics.byLabel('The River Gate, $_chapter, Contents'),
        findsOne,
      );
    });
    handle.dispose();
  });

  test('A name that carries its own number is not numbered again', () {
    expect(saysItsNumber('What the Pilot Knew', 4), isFalse);
    expect(saysItsNumber('Chapter Four: The Pilot', 4), isTrue);
    expect(saysItsNumber('Capítulo cuatro', 4), isTrue);
    expect(saysItsNumber('4. What the Pilot Knew', 4), isTrue);
    expect(saysItsNumber('IV. What the Pilot Knew', 4), isTrue);
    expect(saysItsNumber('Kapitel 4', 4), isTrue);
    expect(saysItsNumber('I Am the Pilot', 4), isFalse);
    expect(saysItsNumber('Partings', 4), isFalse);
  });
}
