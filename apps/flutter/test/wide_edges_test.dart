import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/chats/cover.dart';
import 'package:wordperch_playground/reader/front/parts.dart';
import 'package:wordperch_playground/reader/helpers/on_home.dart';
import 'package:wordperch_playground/reader/primary_bar.dart';
import 'package:wordperch_playground/reader/watch/phone_cards.dart';
import 'package:wordperch_playground/reader/wide/ask_field.dart';
import 'package:wordperch_playground/reader/wide/book.dart';
import 'package:wordperch_playground/ui/book_cloth.dart';
import 'package:wordperch_playground/ui/glass_surface.dart';
import 'package:wordperch_playground/ui/title_search.dart';

import 'support/films.dart';
import 'support/phone_tour.dart';

const _upright = Size(834, 1194), _wide = Size(1440, 900);

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets('every page of an upright tablet keeps the same edges', (
    tester,
  ) async {
    await PhoneTour.run(tester, screen: _upright, (tour) async {
      Rect only(Finder what) => tester.getRect(what.hitTestable().first);
      final account = <String, Rect>{};
      for (final page in const ['home', 'chats', 'search']) {
        await tour.visit([page]);
        await tour.settle(20);
        expect(find.byType(AccountBadge).hitTestable(), findsOneWidget);
        account[page] = only(find.byType(AccountBadge));
        if (page == 'chats') {
          final bar = tester.getRect(find.byType(TitleSearch));
          final field = tester.getRect(find.byType(AskField));
          expect((bar.left, bar.right), (44, 790));
          expect((field.left, field.right), (44, 790));
          expect(only(find.byType(ChatCover)).left, 44);
        }
        if (page == 'search') {
          final field = find.ancestor(
            of: find.byType(TextField),
            matching: find.byType(GlassSurface),
          );
          expect((only(field).left, only(field).right), (44, 790));
        }
      }
      expect(account.values.toSet(), hasLength(1), reason: '$account');
    });
  });

  testWidgets('a camera at the side takes nothing off the other end', (
    tester,
  ) async {
    const window = Size(1194, 834), camera = 84.5, corner = 46.5;
    await PhoneTour.run(
      tester,
      screen: window,
      edges: const FakeViewPadding(left: camera, right: corner),
      (tour) async {
        for (final page in const ['home', 'library', 'notes']) {
          await tour.visit([page]);
          await tour.settle(20);
          final badge = tester.getRect(
            find.byType(AccountBadge).hitTestable().first,
          );
          expect(badge.right, lessThanOrEqualTo(window.width - corner - 20));
        }
      },
    );
  });

  for (final window in const [_upright, Size(1179, 820), _wide]) {
    testWidgets('a new book says its length once at $window', (tester) async {
      await PhoneTour.run(tester, screen: window, state: 'catalogue', (
        tour,
      ) async {
        final book = tour.library.books.firstWhere(
          (one) => one['progressPercent'] == 0,
        );
        await tour.visit(['book', book['id'] as String]);
        await tour.settle(30);
        Finder said(String words) => find.descendant(
          of: find.byType(WideBook),
          matching: find.text(words),
        );
        expect(
          tester.getCenter(said('Details')).dy,
          moreOrLessEquals(
            tester.getCenter(said('Chapters').last).dy,
            epsilon: 1,
          ),
        );
        expect(said('X-Ray stays spoiler-safe'), findsOneWidget);
        expect(said('at your pace'), findsNothing);
        await tester.drag(
          find.byType(CustomScrollView).hitTestable().first,
          const Offset(0, -3000),
        );
        await tour.settle(30);
        final last = tester.getRect(said('X-Ray stays spoiler-safe'));
        final bar = tester.getRect(find.text('Page').hitTestable());
        expect(last.bottom, lessThan(bar.top - 14));
      });
    });
  }

  testWidgets('the offer of a helper is as tall as its words', (tester) async {
    await PhoneTour.run(tester, screen: _wide, (tour) async {
      tour.library.helpers.offered = true;
      await tour.session.lookAgain();
      await tour.settle(20);
      final panel = find.descendant(
        of: find.byType(HelperOffer),
        matching: find.byType(FrontPanel),
      );
      expect(tester.getSize(panel).height, lessThan(100));
    });
  });

  testWidgets('a film without a still is a quiet colour, not a black box', (
    tester,
  ) async {
    final server = FilmServer();
    await PhoneTour.run(tester, screen: _wide, replies: {'*': server.answer}, (
      tour,
    ) async {
      await tour.settle(40);
      final card = find.byType(StillCard).first;
      final title = tester.widget<StillCard>(card).title!;
      expect(
        find.descendant(
          of: card,
          matching: find.byWidgetPredicate(
            (one) =>
                one is DecoratedBox &&
                one.decoration ==
                    BoxDecoration(gradient: BookCloth.of(title).face),
          ),
        ),
        findsOneWidget,
      );
    });
  });
}
