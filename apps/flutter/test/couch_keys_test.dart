import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/couch/chats.dart';
import 'package:wordperch_playground/reader/front/couch/hero.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/ui/couch/menu.dart';

import 'support/couch.dart';

void main() {
  testWidgets('opening the app reads on with one key', (tester) async {
    await Couch.app(tester, (couch) async {
      expect(couch.focused, startsWith('Listen'));
      await couch.walk(
        'Read on after opening the app',
        [Remote.select],
        most: 1,
        sees: find.byType(ReadingPage),
      );
    });
  });

  testWidgets('Back opens the menu, and Right or OK closes it again', (
    tester,
  ) async {
    await Couch.app(tester, (couch) async {
      await couch.press(Remote.arrowRight);
      final before = couch.focused;
      expect(before, isNot(startsWith('Listen')));
      await couch.walk('Open', [Remote.goBack], most: 1, to: 'Home');
      await couch.walk('Close', [Remote.arrowRight], most: 1, to: before);
      final menu = tester.widget<AnimatedOpacity>(
        find
            .descendant(
              of: find.byType(MenuDoor),
              matching: find.byType(AnimatedOpacity),
            )
            .first,
      );
      expect(menu.opacity, 0);
      expect(
        tester
            .renderObject<RenderAnimatedOpacity>(
              find
                  .descendant(
                    of: find.byType(MenuDoor),
                    matching: find.byType(FadeTransition),
                  )
                  .first,
            )
            .opacity
            .value,
        0,
      );
      await couch.walk('Open', [Remote.goBack], most: 1, to: 'Home');
      await couch.walk('Close', [Remote.select], most: 1, to: before);
      await couch.walk(
        'Up opens it too',
        [Remote.arrowUp],
        most: 1,
        to: 'Home',
      );
    });
  });

  testWidgets('the menu tells how to open it until it was opened once', (
    tester,
  ) async {
    await Couch.app(tester, (couch) async {
      expect(find.text('Press Back for Menu'), findsOneWidget);
      await couch.back();
      await couch.press(Remote.arrowRight);
      expect(find.text('Press Back for Menu'), findsNothing);
    });
  });

  testWidgets('every place is reached from deep in Home with Back', (
    tester,
  ) async {
    for (final scale in [1.0, 1.5]) {
      await Couch.app(tester, textScale: scale, (couch) async {
        await couch.press(Remote.arrowDown, 2);
        await couch.back();
        expect(couch.focused, 'Home');
        final seen = <String>[];
        await couch.press(Remote.arrowUp, 3);
        for (var i = 0; i < 8; i++) {
          if (seen.lastOrNull != couch.focused) seen.add(couch.focused);
          await couch.press(Remote.arrowDown);
        }
        expect(seen.skip(1), [
          'Search',
          'Home',
          'Library',
          'Chats',
          'Notebook',
          'Settings',
        ]);
        expect(tester.takeException(), isNull);
        await couch.along(Remote.arrowUp, 'Chats');
        await couch.press(Remote.select);
        expect(find.byType(CouchChats), findsOneWidget);
        expect(tester.takeException(), isNull);
      });
    }
  });

  testWidgets('a book underway says what is left of it, not its length', (
    tester,
  ) async {
    await Couch.app(tester, (couch) async {
      final hero = find.byType(CouchHeroPage);
      final page = tester.widget<CouchHeroPage>(hero);
      expect(page.book.percent, inExclusiveRange(0, 100));
      final line = find.descendant(
        of: hero,
        matching: find.textContaining(RegExp(r'Chapter.*(to go|% read)')),
      );
      expect(line, findsOneWidget);
      expect(
        find.descendant(of: hero, matching: find.textContaining('About ')),
        findsNothing,
      );
    });
  });

  testWidgets('the hero turns to the next book past its last button', (
    tester,
  ) async {
    await Couch.app(tester, (couch) async {
      final first = tester.widget<CouchHeroPage>(find.byType(CouchHeroPage));
      await couch.along(Remote.arrowRight, 'More', most: 4);
      await couch.press(Remote.arrowRight);
      final next = tester.widget<CouchHeroPage>(find.byType(CouchHeroPage));
      expect(next.book.id, isNot(first.book.id));
      await couch.press(Remote.arrowLeft, 3);
      expect(couch.focused, startsWith('Listen'));
      await couch.press(Remote.arrowLeft);
      final back = tester.widget<CouchHeroPage>(find.byType(CouchHeroPage));
      expect(back.book.id, first.book.id);
    });
  });
}
