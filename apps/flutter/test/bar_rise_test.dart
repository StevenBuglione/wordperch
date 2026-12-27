import 'dart:io';
import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/library_session.dart';
import 'package:wordperch_playground/reader/listening/heard_cover.dart';
import 'package:wordperch_playground/reader/listening/heard_page.dart';
import 'package:wordperch_playground/reader/listening_controls.dart';
import 'package:wordperch_playground/reader/player_lift.dart';
import 'package:wordperch_playground/reader/reading_lift.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/reader/watch/film_strip.dart';
import 'package:wordperch_playground/reader/watch/phone_player.dart';
import 'package:wordperch_playground/reader/workspace.dart';
import 'package:wordperch_playground/ui/cover_light.dart';
import 'package:wordperch_playground/ui/glass_surface.dart';
import 'package:wordperch_playground/ui/phone_tabs.dart';

import 'support/evening.dart';
import 'support/film_scene.dart';
import 'support/phone_tour.dart';
import 'support/recording.dart';

class _Whole extends Recording {
  _Whole({super.jacket, super.names, super.leftInBook});

  @override
  String? chapterIn(ReaderStrings words) => null;
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  final tabs = find.byType(PhoneTabs);

  Future<void> photograph(PhoneTour tour, String name) async {
    final folder = Platform.environment['BAR_PICTURES'];
    if (folder == null) return;
    await tour.photograph('$folder/$name.png');
  }

  Future<Uint8List> painted() async {
    final recorder = ui.PictureRecorder();
    Canvas(recorder).drawRect(
      const Rect.fromLTWH(0, 0, 60, 60),
      Paint()..color = const Color(0xff2f6fae),
    );
    final image = await recorder.endRecording().toImage(60, 60);
    final bytes = await image.toByteData(format: ui.ImageByteFormat.png);
    return bytes!.buffer.asUint8List();
  }

  Future<void> recording(
    WidgetTester tester,
    Future<void> Function(PhoneTour tour) body, {
    String? name = 'Open sea',
    bool whole = false,
  }) => evening(tester, (evening) async {
    final tour = evening.tour;
    await tester.binding.handlePopRoute();
    await tour.settle(20);
    final session =
        (tester.state(find.byType(Workspace)) as dynamic).session
            as LibrarySession;
    final jacket = await tester.runAsync(painted);
    session.playRecording!(
      (whole ? _Whole.new : Recording.new)(
          jacket: jacket,
          names: ['Harbour', name],
          leftInBook: const Duration(hours: 2),
        )
        ..chapterHere = 1
        ..playing = true,
    );
    await tour.settle(24);
    await tester.binding.handlePopRoute();
    await tour.settle(40);
    expect(find.byType(PlayerLift), findsOneWidget);
    for (var i = 0; i < 10; i++) {
      await tour.loadPictures();
      await tour.settle(4);
    }
    await body(tour);
  });

  testWidgets('the tabs make way for a raised player from its first frame', (
    tester,
  ) async {
    await recording(tester, (tour) async {
      Rect inBar(Finder what) => tester.getRect(
        find.descendant(of: find.byType(PlayerLift), matching: what).first,
      );
      final title = find.text('The Night Ferry');
      var left = inBar(title).left;
      final rest = tester.getRect(tabs);
      final bar = tester.getRect(find.byType(PlayerLift));
      final finger = await tester.startGesture(bar.center.translate(-20, 0));
      for (var up = 0; up < 330; up += 6) {
        await finger.moveBy(const Offset(0, -6));
        await tester.pump();
        final card = find.byType(LiftedPlayer);
        if (card.evaluate().isEmpty) continue;
        final frame = tester.getRect(card), below = tester.getRect(tabs);
        expect(below.top, greaterThanOrEqualTo(frame.bottom), reason: '$up');
        final controls = tester.getRect(
          find.descendant(of: card, matching: find.byType(ListeningControls)),
        );
        expect(controls.top, lessThan(below.top), reason: '$up');
        final name = inBar(title), cover = inBar(find.byType(HeardCover));
        expect(name.deflate(3).overlaps(cover), isFalse, reason: '$up');
        if (up < 100) expect(name.left, closeTo(left, 6), reason: '$up');
        left = name.left;
      }
      expect(tester.getRect(tabs).top, greaterThan(874));
      await finger.moveBy(const Offset(0, 330));
      await finger.up();
      await tour.settle(30);
      expect(find.byType(HeardPage), findsNothing);
      expect(tester.getRect(tabs), rest);
    });
  });

  for (final (named, whole, says) in const [
    ('Open sea', false, 'Chapter 2, Open sea'),
    (null, false, 'Chapter 2'),
    (null, true, '2 h left in the book'),
  ]) {
    testWidgets('the bar and the raised player both say $says', (tester) async {
      await recording(tester, name: named, whole: whole, (tour) async {
        final bar = tester.getRect(find.byType(PlayerLift));
        Iterable<String?> said() => find
            .descendant(
              of: find.byType(PlayerLift),
              matching: find.byType(Text),
            )
            .evaluate()
            .map((one) => (one.widget as Text).data);
        final rest = said().toList();
        expect(rest.last, says);
        final finger = await tester.startGesture(bar.center.translate(-20, 0));
        for (var up = 0; up < 120; up += 6) {
          await finger.moveBy(const Offset(0, -6));
          await tester.pump();
          expect(said(), rest, reason: '$up');
        }
        await finger.up();
        await tour.settle(40);
      });
    });
  }

  testWidgets('a raised player has its light in its first frame', (
    tester,
  ) async {
    await recording(tester, (tour) async {
      final bar = tester.getRect(find.byType(PlayerLift));
      final finger = await tester.startGesture(bar.center.translate(-20, 0));
      while (find.byType(LiftedPlayer).evaluate().isEmpty) {
        await finger.moveBy(const Offset(0, -12));
        await tester.pump();
      }
      final light = find.descendant(
        of: find.byType(LiftedPlayer),
        matching: find.byType(CoverLight),
      );
      expect(light, findsOneWidget);
      final image = tester.widget<RawImage>(
        find.descendant(of: light, matching: find.byType(RawImage)),
      );
      expect(image.image, isNotNull);
      await finger.up();
      await tour.settle(40);
    });
  });

  testWidgets('the tabs are back after a raised player opened and left', (
    tester,
  ) async {
    await recording(tester, (tour) async {
      final rest = tester.getRect(tabs);
      final bar = tester.getRect(find.byType(PlayerLift));
      await tester.flingFrom(
        bar.center.translate(-20, 0),
        const Offset(0, -220),
        900,
      );
      await tester.pump();
      expect(tester.getRect(tabs).top, greaterThan(rest.top + 40));
      await tour.settle(40);
      expect(find.byType(HeardPage), findsOneWidget);
      await tester.binding.handlePopRoute();
      await tour.settle(40);
      expect(find.byType(HeardPage), findsNothing);
      expect(tester.getRect(tabs), rest);
    });
  });

  filmVisit('a film pulled up stays clear of the tabs and opens', (
    scene,
  ) async {
    final tester = scene.tester;
    final glass = find.descendant(
      of: find.byType(FilmStrip),
      matching: find.byType(GlassSurface),
    );
    final rest = tester.getRect(tabs), bar = tester.getRect(glass.first);
    final finger = await tester.startGesture(bar.center.translate(-20, 0));
    for (var up = 0; up < 180; up += 12) {
      await finger.moveBy(const Offset(0, -12));
      await tester.pump(const Duration(milliseconds: 16));
      expect(tester.getRect(tabs), rest, reason: '$up');
      expect(
        tester.getRect(glass.first).bottom,
        lessThanOrEqualTo(bar.bottom + .5),
        reason: '$up',
      );
      await photograph(scene.tour, 'film-$up');
    }
    await finger.up();
    await scene.tour.settle();
    expect(find.byType(PhonePlayer), findsOneWidget);
    await scene.tour.tap('Close');
    await scene.tour.settle(40);
    expect(tester.getRect(tabs), rest);
    expect(tester.getRect(glass.first), bar);
  }, watched: agoSeconds(const Duration(hours: 1)));

  testWidgets('the tabs make way for a book too', (tester) async {
    await evening(tester, (evening) async {
      final tour = evening.tour;
      await tester.binding.handlePopRoute();
      await tour.settle(40);
      await tour.tap('Library');
      await tester.pump(const Duration(seconds: 8));
      await tour.settle(40);
      final strip = find.byType(ReadingLift);
      expect(strip, findsOneWidget);
      final rest = tester.getRect(tabs), bar = tester.getRect(strip);
      final finger = await tester.startGesture(bar.center.translate(-20, 0));
      for (var up = 0; up < 180; up += 6) {
        await finger.moveBy(const Offset(0, -6));
        await tester.pump();
        final sheet = find.byType(ReadingGlimpse);
        if (sheet.evaluate().isEmpty) continue;
        expect(
          tester.getRect(tabs).top,
          greaterThanOrEqualTo(tester.getRect(sheet).bottom),
          reason: '$up',
        );
      }
      await finger.up();
      await tour.settle(4);
      await tour.loadPictures();
      await tour.settle(40);
      expect(find.byType(ReadingPage), findsOneWidget);
      await tester.binding.handlePopRoute();
      await tour.settle(40);
      expect(tester.getRect(tabs), rest);
    });
  });
}
