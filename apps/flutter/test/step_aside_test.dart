import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/front/author_page.dart';
import 'package:wordperch_playground/reader/front/reading_button.dart';
import 'package:wordperch_playground/reader/front/seated_cover.dart';
import 'package:wordperch_playground/reader/held_bar.dart';
import 'package:wordperch_playground/ui/glass_surface.dart';

import 'support/evening.dart';
import 'support/kept_book.dart';
import 'support/phone_tour.dart';

void main() {
  setUpAll(PhoneTour.loadFonts);

  final bar = find.byType(HeldBar).hitTestable();

  double shown(WidgetTester tester) =>
      GlassFade.of(tester.element(find.byType(HeldBar).first));

  Future<void> go(PhoneTour tour, String tab) async {
    await tour.tap(tab);
    await tour.settle(24);
  }

  Future<void> photograph(PhoneTour tour, String name) async {
    final folder = Platform.environment['BOOK_PICTURES'];
    if (folder == null) return;
    await tour.loadPictures();
    await tour.photograph('$folder/$name.png');
  }

  testWidgets('the bar steps aside while Resume is on screen', (tester) async {
    await evening(tester, (evening) async {
      final tour = evening.tour;
      await tester.binding.handlePopRoute();
      await tour.settle(40);
      expect(find.text('Resume').hitTestable(), findsOneWidget);
      expect(bar, findsNothing);
      await photograph(tour, 'home-resume');

      await go(tour, 'Library');
      expect(bar, findsOneWidget);
      await photograph(tour, 'library-bar');
      await go(tour, 'Home');
      expect(bar, findsNothing);

      final finger = await tester.startGesture(const Offset(200, 600));
      for (var i = 0; i < 38; i++) {
        await finger.moveBy(const Offset(0, -18));
        await tester.pump(const Duration(milliseconds: 16));
      }
      await finger.up();
      await tour.settle(60);
      expect(bar, findsOneWidget);
      await photograph(tour, 'home-scrolled');
    });
  });

  testWidgets('the bar comes once Resume is behind the clock and title', (
    tester,
  ) async {
    await evening(tester, (evening) async {
      final tour = evening.tour;
      await tester.binding.handlePopRoute();
      await tour.settle(40);
      final resume = find.widgetWithText(ReadingButton, 'Resume').first;
      final home = Scrollable.of(tester.element(resume)).position;
      Future<void> put(double middle) async {
        home.jumpTo(home.pixels + tester.getCenter(resume).dy - middle);
        await tour.settle(24);
        expect(tester.getCenter(resume).dy, closeTo(middle, .5));
      }

      const covered = 59.0 + 44;
      await put(covered + 12);
      expect(bar, findsNothing);
      await put(covered - 3);
      expect(bar, findsOneWidget);
      await photograph(tour, 'home-behind-clock');
      await put(31);
      expect(bar, findsOneWidget);
      await put(covered + 12);
      expect(bar, findsNothing);
    });
  });

  testWidgets('it fades away as Home comes back', (tester) async {
    await evening(tester, (evening) async {
      final tour = evening.tour;
      await tester.binding.handlePopRoute();
      await tour.settle(40);
      await go(tour, 'Library');
      expect(shown(tester), 1);
      await tester.tap(find.text('Home').hitTestable().last);
      final seen = <double>[];
      for (var i = 0; i < 40; i++) {
        await tester.pump(const Duration(milliseconds: 16));
        seen.add(shown(tester));
      }
      expect(seen.last, 0);
      final falling = [...seen]..sort((a, b) => b.compareTo(a));
      expect(seen, orderedEquals(falling));
      expect(seen.where((part) => part > 0 && part < 1).length, greaterThan(8));
    });
  });

  testWidgets('a held cover or Resume leaves the bar where it was', (
    tester,
  ) async {
    await evening(tester, (evening) async {
      final tour = evening.tour;
      await tester.binding.handlePopRoute();
      await tour.settle(40);

      Future<void> hold(Finder held, double bar) async {
        final seen = <double>{};
        final page = ModalRoute.of(tester.element(held))!;
        Future<void> watch() async {
          for (var i = 0; i < 50; i++) {
            await tester.pump(const Duration(milliseconds: 16));
            seen.add(shown(tester));
          }
        }

        final finger = await tester.startGesture(tester.getCenter(held));
        await watch();
        await finger.up();
        await watch();
        expect(page.isCurrent, isFalse);
        await photograph(tour, 'home-held-${bar.round()}');
        await tester.binding.handlePopRoute();
        await watch();
        expect(page.isCurrent, isTrue);
        expect(seen, {bar});
      }

      final resume = find.widgetWithText(ReadingButton, 'Resume').first;
      await hold(find.byType(CoverButton).first, 0);
      await hold(resume, 0);
      final home = Scrollable.of(tester.element(resume)).position;
      home.jumpTo(home.pixels + tester.getCenter(resume).dy - 60);
      await tour.settle(60);
      expect(shown(tester), 1);
      await hold(find.byType(SeatedCover).hitTestable().first, 1);
    });
  });

  testWidgets('it stays for another book than the one Resume opens', (
    tester,
  ) async {
    await evening(tester, (evening) async {
      final tour = evening.tour;
      await tester.binding.handlePopRoute();
      await tour.settle(40);
      final shows = tour.session.resumeShown;
      expect(shows.value, tour.session.readingSpot.value!.book.id);
      expect(bar, findsNothing);
      shows.value = 'another book';
      await tour.settle(24);
      expect(bar, findsOneWidget);
    });
  });

  testWidgets('a playing book keeps its bar until it is paused', (
    tester,
  ) async {
    await evening(tester, (evening) async {
      final tour = evening.tour;
      await keepListening(tour);
      await tour.tap('Play');
      await go(tour, 'Home');
      expect(tour.session.resumeShown.value, isNotNull);
      expect(bar, findsOneWidget);
      await photograph(tour, 'home-playing');
      await tour.tap('Pause');
      await tour.settle(24);
      expect(bar, findsNothing);
    });
  });
}
