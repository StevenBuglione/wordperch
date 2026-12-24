import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/cover_press.dart';
import 'package:wordperch_playground/reader/details.dart';
import 'package:wordperch_playground/ui/cover_lift.dart';
import 'package:wordperch_playground/ui/cover_menu.dart';
import 'package:wordperch_playground/ui/growing_glass.dart';
import 'package:wordperch_playground/ui/growing_menu.dart';
import 'package:wordperch_playground/ui/held_shade.dart';

import 'support/page_measure.dart';
import 'support/phone_tour.dart';

const phone = Size(402, 874);
const room = Rect.fromLTRB(8, 59, 394, 840);

final _sheets = find.byElementPredicate(
  (element) => element.renderObject is RenderLiftSheet,
);

Finder _cover(Finder press) =>
    find.descendant(of: press, matching: _sheets).first;

Rect _seen(WidgetTester tester, Finder cover) =>
    placeOf(tester.element(cover))!;

HeldShadeState _menu(WidgetTester tester) =>
    tester.state<HeldShadeState>(find.byType(HeldShade));

Rect _lifted(WidgetTester tester) =>
    tester.widget<CoverMenu>(find.byType(CoverMenu)).picture.now;

Future<void> _wait(WidgetTester tester, int milliseconds) async {
  for (var at = 0; at < milliseconds; at += 16) {
    await tester.pump(const Duration(milliseconds: 16));
  }
}

void main() {
  test('Covers grow as they do on iOS, whatever their size', () {
    for (final (cover, waiting, lifted) in const [
      (Size(60, 90), 1.152, 1.144),
      (Size(88, 132), 1.111, 1.150),
      (Size(120, 180), 1.081, 1.143),
      (Size(190, 270), 1.058, 1.096),
      (Size(250, 370), 1.040, 1.069),
    ]) {
      expect(LiftLook.waiting(cover), closeTo(waiting, .007));
      expect(LiftLook.lifted(cover), closeTo(lifted, .007));
    }
  });

  setUpAll(PhoneTour.loadFonts);

  group('A held cover finds its place', () {
    test('it grows where it is when there is room', () {
      const rest = Rect.fromLTWH(140, 200, 120, 180);
      final place = LiftLook.place(rest, menu: 200, room: room);
      expect(place.center, rest.center);
      expect(place.width, closeTo(137.2, .1));
    });

    test('it leaves the clock, the edges and the bottom', () {
      for (final corner in const [
        Offset(-20, 20),
        Offset(330, 20),
        Offset(-20, 760),
        Offset(330, 760),
      ]) {
        final place = LiftLook.place(
          corner & const Size(120, 180),
          menu: 200,
          room: room,
        );
        expect(place.left, greaterThanOrEqualTo(room.left));
        expect(place.top, greaterThanOrEqualTo(room.top));
        expect(place.right, lessThanOrEqualTo(room.right));
        expect(place.bottom, lessThanOrEqualTo(room.bottom));
      }
    });

    test('it makes way for its menu, and gets smaller only as a last step', () {
      for (final (rest, menu) in const [
        (Rect.fromLTWH(100, 300, 200, 300), 260.0),
        (Rect.fromLTWH(100, 350, 200, 300), 260.0),
        (Rect.fromLTWH(60, 200, 280, 420), 400.0),
      ]) {
        final place = LiftLook.place(rest, menu: menu, room: room);
        final below = place.bottom + LiftLook.gap + menu <= room.bottom + .01;
        final above = place.top - LiftLook.gap - menu >= room.top - .01;
        expect(below || above, isTrue, reason: '$rest');
        expect(place.top, greaterThanOrEqualTo(room.top - .01));
        final whole = rest.height * LiftLook.lifted(rest.size);
        expect(
          place.height,
          whole + LiftLook.gap + menu <= room.height
              ? closeTo(whole, .01)
              : lessThan(whole),
        );
      }
    });
  });

  for (final (mode, shade) in [('DARK', .48), ('PAPER', .2)]) {
    testWidgets('A held cover grows and the page dims in $mode', (
      tester,
    ) async {
      await PhoneTour.run(
        tester,
        (tour) async {
          final press = find.byType(CoverPress).first, cover = _cover(press);
          final rest = _seen(tester, cover);
          final finger = await tester.startGesture(rest.center);
          await _wait(tester, 640);
          final waiting = _seen(tester, cover);
          expect(
            waiting.width / rest.width,
            closeTo(LiftLook.waiting(rest.size), .005),
          );
          expect(waiting.center, within(distance: .1, from: rest.center));
          expect(find.byType(CoverMenu), findsNothing);

          await _wait(tester, 100);
          final menu = _menu(tester);
          expect(menu.dim, inExclusiveRange(0, 1));
          await _wait(tester, 700);
          expect(menu.dim, 1);
          expect(menu.shade, closeTo(menu.dim * shade, .001));
          expect(
            _lifted(tester).width / rest.width,
            closeTo(LiftLook.lifted(rest.size), .002),
          );

          await finger.up();
          await _wait(tester, 100);
          expect(find.byType(CoverMenu), findsOneWidget);
          await tester.tapAt(const Offset(12, 860));
          await _wait(tester, 100);
          expect(menu.dim, inExclusiveRange(0, .7));
          await _wait(tester, 260);
          expect(menu.dim, 0);
          expect(_lifted(tester).width, closeTo(rest.width, rest.width * .01));
          final sheet = tester.renderObject<RenderLiftSheet>(cover);
          var blinks = 0;
          for (var at = 0; at < 60; at++) {
            await tester.pump(const Duration(milliseconds: 8));
            final gone = find.byType(CoverMenu).evaluate().isEmpty;
            if (gone && (sheet.hidden || _seen(tester, cover) != rest)) {
              blinks++;
            }
          }
          expect(find.byType(CoverMenu), findsNothing);
          expect(blinks, 0);
          expect(_seen(tester, cover), rest);
        },
        screen: phone,
        appearance: mode,
      );
    });
  }

  testWidgets('The menu of a held cover comes from the cover in one piece', (
    tester,
  ) async {
    await PhoneTour.run(tester, (tour) async {
      final cover = _cover(find.byType(CoverPress).first);
      final rest = _seen(tester, cover);
      final finger = await tester.startGesture(rest.center);
      while (find.byType(GrowingGlass).evaluate().isEmpty) {
        await tester.pump(const Duration(milliseconds: 8));
      }
      expect(
        find.descendant(
          of: find.byType(GrowingGlass),
          matching: find.text('About the book'),
        ),
        findsOneWidget,
      );
      final found = find.byType(GrowingGlass);
      final seen = <(double, Offset, double)>[];
      Future<void> film(int frames) async {
        for (var at = 0; at < frames; at++) {
          await tester.pump(const Duration(milliseconds: 8));
          if (found.evaluate().isEmpty) return;
          final glass = tester.widget<GrowingGlass>(found);
          final size = tester.getSize(found);
          final presence = glass.presence!();
          expect(glass.tip!(size), isNull);
          if (presence <= 0) continue;
          final body = glass.shape(size).outerRect;
          seen.add((
            presence,
            body.center + tester.getTopLeft(found),
            body.width / size.width,
          ));
        }
      }

      await film(60);
      expect(seen.first.$1, lessThan(.5));
      expect(seen.first.$3, lessThan(.5));
      expect(
        (seen.first.$2 - _lifted(tester).center).distance,
        lessThan((seen.last.$2 - _lifted(tester).center).distance / 2),
      );
      expect(seen.last.$1, 1);
      expect(seen.last.$3, closeTo(1, .001));
      seen.clear();
      await finger.up();
      await tester.tapAt(const Offset(12, 860));
      await film(80);
      expect(seen.length, lessThan(14));
      expect(seen.last.$3, lessThan(.5));
    }, screen: phone);
  });

  testWidgets('A scroll that starts while waiting lets the cover shrink', (
    tester,
  ) async {
    await PhoneTour.run(tester, (tour) async {
      final cover = _cover(find.byType(CoverPress).first);
      final rest = _seen(tester, cover).size;
      final finger = await tester.startGesture(_seen(tester, cover).center);
      await _wait(tester, 300);
      final grown = _seen(tester, cover).width;
      expect(grown, greaterThan(rest.width * 1.02));
      await finger.moveBy(const Offset(0, -24));
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 16));
      expect(
        _seen(tester, cover).width,
        inExclusiveRange(rest.width * 1.01, grown + .01),
      );
      await _wait(tester, 900);
      expect(find.byType(CoverMenu), findsNothing);
      await finger.moveBy(const Offset(0, 24));
      await finger.up();
      await tour.settle();
      expect(_seen(tester, cover).width, closeTo(rest.width, .1));
    }, screen: phone);
  });

  testWidgets('With reduced motion a held cover only dims the page', (
    tester,
  ) async {
    tester.platformDispatcher.accessibilityFeaturesTestValue =
        const FakeAccessibilityFeatures(disableAnimations: true);
    addTearDown(tester.platformDispatcher.clearAccessibilityFeaturesTestValue);
    await PhoneTour.run(tester, (tour) async {
      final cover = _cover(find.byType(CoverPress).first);
      final rest = _seen(tester, cover);
      final finger = await tester.startGesture(rest.center);
      await _wait(tester, 640);
      expect(_seen(tester, cover), rest);
      await _wait(tester, 80);
      expect(_menu(tester).dim, inExclusiveRange(0, 1));
      await _wait(tester, 300);
      expect(_menu(tester).dim, 1);
      expect(_lifted(tester), rest);
      await finger.up();
    }, screen: phone);
  });

  testWidgets('About the book opens from the lifted cover', (tester) async {
    await PhoneTour.run(tester, (tour) async {
      final cover = _cover(find.byType(CoverPress).first);
      final rest = _seen(tester, cover);
      final finger = await tester.startGesture(rest.center);
      await _wait(tester, 1200);
      await finger.up();
      final picture = tester.widget<CoverMenu>(find.byType(CoverMenu)).picture;
      await tester.tap(find.text('About the book'));
      await tester.pump();
      expect(
        _seen(tester, cover).width,
        closeTo(rest.width * LiftLook.lifted(rest.size), 1),
      );
      await tester.pump(const Duration(milliseconds: 16));
      expect(picture.shown.value, isFalse);
      await tour.settle();
      expect(find.byType(BookDetails), findsOneWidget);
      await tour.tap('Back');
      expect(_seen(tester, cover), rest);
    }, screen: phone);
  });

  for (final (screen, scale) in const [
    (phone, 1.0),
    (Size(375, 667), 1.0),
    (Size(320, 568), 1.0),
    (Size(375, 667), 2.0),
  ]) {
    testWidgets('No cover hides behind its menu on $screen at $scale', (
      tester,
    ) async {
      await PhoneTour.run(
        tester,
        (tour) async {
          var held = 0;
          for (final (path, down) in const [
            (['home'], 0.0),
            (['home'], 160.0),
            (['home'], 380.0),
            (['library'], 0.0),
            (['library'], 160.0),
            (['library'], 280.0),
            (['shelf', 'author', '003', 'Mae Linden'], 0.0),
            (['shelf', 'author', '003', 'Mae Linden'], 160.0),
          ]) {
            await tour.visit(path);
            if (down > 0) {
              await tester.dragFrom(
                Offset(4, screen.height * .7),
                Offset(0, -down),
              );
              await tour.settle(60);
            }
            final covers = find.byType(CoverPress).hitTestable();
            for (var i = 0; i < covers.evaluate().length; i++) {
              final inside = find.descendant(
                of: covers.at(i),
                matching: _sheets,
              );
              if (inside.evaluate().isEmpty) continue;
              final rest = _seen(tester, inside.first);
              final finger = await tester.startGesture(
                tester.getCenter(covers.at(i)),
              );
              await _wait(tester, 1200);
              final cover = _lifted(tester);
              final menu = _seen(tester, find.byType(GrowingMenu));
              final where = '$path $i: $rest, $cover, $menu';
              held++;
              expect(cover.overlaps(menu), isFalse, reason: where);
              expect(cover.top, greaterThanOrEqualTo(74.9), reason: where);
              expect(cover.left, greaterThanOrEqualTo(15.9), reason: where);
              expect(
                cover.right,
                lessThanOrEqualTo(screen.width - 15.9),
                reason: where,
              );
              expect(
                cover.bottom,
                lessThanOrEqualTo(screen.height - 49.9),
                reason: where,
              );
              await finger.up();
              await tester.tapAt(Offset(2, screen.height - 2));
              await tour.settle(60);
              expect(find.byType(CoverMenu), findsNothing);
            }
          }
          expect(held, greaterThan(4));
        },
        screen: screen,
        textScale: scale,
      );
    });
  }

  for (final (name, path) in const [
    ('A search result', ['search']),
    ('A book by an author', ['shelf', 'author', '003', 'Mae Linden']),
    ('A book in a series', ['shelf', 'series', '12', 'The Harbour novels']),
  ]) {
    testWidgets('$name can be held by its cover', (tester) async {
      await PhoneTour.run(tester, (tour) async {
        await tour.visit(path);
        if (path.first == 'search') {
          await tester.enterText(find.byType(EditableText).first, 'river');
          await tour.settle(60);
        }
        final finger = await tester.startGesture(
          _seen(tester, _cover(find.byType(CoverPress).hitTestable())).center,
        );
        await _wait(tester, 1200);
        expect(_menu(tester).dim, 1);
        await finger.up();
        expect(find.text('About the book'), findsOneWidget);
      }, screen: phone);
    });
  }
}
