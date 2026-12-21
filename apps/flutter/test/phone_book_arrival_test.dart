import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/book_route.dart';
import 'package:wordperch_playground/reader/details.dart';
import 'package:wordperch_playground/ui/glass_flight.dart';

import 'library_test.dart' show click;
import 'phone_playback_path_test.dart' show loadPhoneFonts, openPhone;
import 'review_test.dart' show button;

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  setUpAll(loadPhoneFonts);
  testWidgets('iOS book controls restore live glass when the cover settles', (
    t,
  ) async {
    await openPhone(t);
    await t.tap(button('Details').first);
    await t.pump();
    await t.pump(const Duration(milliseconds: 135));
    final flight = find.byType(GlassFlight);
    expect(t.widget<GlassFlight>(flight).moving, isTrue);
    final filters = find.descendant(
      of: flight,
      matching: find.byType(BackdropFilter),
    );
    expect(
      t.widgetList<BackdropFilter>(filters).any((f) => !f.enabled),
      isTrue,
    );
    await t.pumpAndSettle();
    expect(t.widget<GlassFlight>(flight).moving, isFalse);
    expect(t.widgetList<BackdropFilter>(filters), isNotEmpty);
    expect(
      t.widgetList<BackdropFilter>(filters).every((f) => f.enabled),
      isTrue,
    );
    await click(t, 'Back');
    expect(flight, findsNothing);
    await t.pumpWidget(const SizedBox.shrink());
  }, variant: TargetPlatformVariant.only(TargetPlatform.iOS));
  for (final name in ['The River Gate', 'The Last Light']) {
    testWidgets(
      'Opening $name keeps the tabs still and reveals the page from its jacket',
      (t) async {
        await openPhone(t);
        final bounds = t.getRect(button('Home'));
        await t.tapAt(t.getTopLeft(button(name).first) + const Offset(42, 30));
        await t.pump();
        await t.pump(const Duration(milliseconds: 120));
        final details = find.byType(BookDetails);
        final route = ModalRoute.of(t.element(details))! as BookRoute;
        expect(route.animation!.value, inExclusiveRange(0, 1));
        final frame = find
            .ancestor(of: details, matching: find.byType(ClipRRect))
            .first;
        Rect rect() {
          final box = t.renderObject<RenderBox>(frame);
          final clipper = t.widget<ClipRRect>(frame).clipper!;
          return MatrixUtils.transformRect(
            box.getTransformTo(null),
            clipper.getClip(box.size).outerRect,
          );
        }

        final early = rect();
        expect(early.width, inExclusiveRange(100, 402));
        expect(
          early.center.dx,
          name == 'The River Gate' ? closeTo(201, 2) : lessThan(200),
        );
        await t.pump(const Duration(milliseconds: 90));
        expect(rect().width, greaterThan(early.width));
        for (final tab in button('Home').evaluate()) {
          expect(t.getRect(find.byElementPredicate((e) => e == tab)), bounds);
        }
        await t.pumpAndSettle();
        expect(button('Chapter 1').hitTestable(), findsOneWidget);
        await click(t, 'Back');
        expect(t.getRect(button('Home')), bounds);
        expect(details, findsNothing);
        await t.pumpWidget(const SizedBox.shrink());
      },
    );
  }

  testWidgets('A book can leave the tree during its cover transition', (
    t,
  ) async {
    await openPhone(t);
    await t.tap(button('Details').first);
    await t.pump();
    await t.pump(const Duration(milliseconds: 96));
    expect(find.byType(BookDetails), findsOneWidget);
    await t.pumpWidget(const SizedBox.shrink());
    expect(t.takeException(), isNull);
  });

  testWidgets(
    'Cancel at the edge keeps the book, a longer swipe restores the shelf',
    (t) async {
      await openPhone(t);
      final source = button('The Last Light').first;
      final start = t.getRect(source);
      await click(t, 'Details');
      Future<void> swipe(double distance) async {
        final gesture = await t.startGesture(const Offset(2, 435));
        await gesture.moveBy(const Offset(28, 0));
        await t.pump();
        await gesture.moveBy(Offset(distance, 0));
        await t.pump(const Duration(milliseconds: 100));
        final route = ModalRoute.of(t.element(find.byType(BookDetails)))!;
        expect(route.popGestureInProgress, isTrue);
        expect(route.animation!.value, closeTo(1 - distance / 402, .02));
        await gesture.up();
        await t.pumpAndSettle();
      }

      await swipe(60);
      expect(button('Book actions'), findsOneWidget);
      await swipe(305);
      expect(find.byType(BookDetails), findsNothing);
      expect(t.getRect(source), start);
      await t.pumpWidget(const SizedBox.shrink());
    },
  );
}
