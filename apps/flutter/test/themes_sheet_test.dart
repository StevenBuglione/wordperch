import 'dart:convert';
import 'dart:ui' show Tristate;

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/domain/focus_design.dart';
import 'package:wordperch_playground/domain/page_theme.dart';
import 'package:wordperch_playground/reader/focus/profile.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/reader/reading_session.dart';
import 'package:wordperch_playground/reader/themes/air.dart';
import 'package:wordperch_playground/reader/themes/sheet.dart';
import 'package:wordperch_playground/reader/themes/tiles.dart';
import 'package:wordperch_playground/studio/sample_novel.dart';
import 'package:wordperch_playground/ui/glass_surface.dart';

import 'support/phone_tour.dart';

typedef _Sheet = ({PhoneTour tour, ReadingSession r, FocusProfile focus});

Future<void> _open(
  WidgetTester tester,
  Future<void> Function(_Sheet sheet) body, {
  void Function(ReadingSession r)? before,
  FocusCollection? saved,
  Size screen = const Size(402, 874),
}) => PhoneTour.run(tester, screen: screen, novel: SampleNovel(), (tour) async {
  final session = tour.session;
  await tour.show(ReadingPage(session, tour.book, null));
  await tour.loadPictures();
  await tour.settle(40);
  final r = tester.widget<PageAir>(find.byType(PageAir).first).r;
  if (saved != null) session.focusProfile.collection = saved;
  before?.call(r);
  await tour.settle(20);
  tour.start(showThemes(tour.context, session, r));
  await tour.settle(20);
  await body((tour: tour, r: r, focus: session.focusProfile));
});

bool _chosen(WidgetTester tester, String name) =>
    tester
        .getSemantics(
          find.descendant(
            of: find.byType(ThemesSheet),
            matching: find.bySemanticsLabel(name),
          ),
        )
        .flagsCollection
        .isSelected
        .toBoolOrNull() ??
    false;

FocusCollection _withCopy() => FocusCollection.read(
  jsonEncode({
    'v': 1,
    'themes': [
      for (final preset in FocusPreset.values) FocusDesign(preset),
      const FocusDesign(
        FocusPreset.midnight,
        name: 'Evening',
      ).tint(FocusInk.text, 0xffeecc),
    ],
    'active': 0,
  }),
);

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets('A look saved in Focus can still be chosen there', (
    tester,
  ) async {
    await _open(tester, saved: _withCopy(), before: (r) => r.mode(true), (
      sheet,
    ) async {
      final profile = sheet.focus;
      expect(find.byType(SavedLooks), findsOneWidget);
      expect(_chosen(tester, 'Evening'), isFalse);

      await sheet.tour.tap('Evening');
      expect(profile.collection.current.name, 'Evening');
      expect(profile.collection.own, isTrue);
      expect(_chosen(tester, 'Evening'), isTrue);
      for (final theme in PageTheme.values) {
        expect(
          _chosen(tester, themeName(sheet.tour.context.words, theme)),
          isFalse,
        );
      }

      await sheet.tour.tap('Moss');
      expect(profile.collection.own, isFalse);
      expect(sheet.r.look.theme, PageTheme.moss);
      expect(_chosen(tester, 'Evening'), isFalse);
      expect(_chosen(tester, 'Moss'), isTrue);
      expect(profile.collection.copies.single.name, 'Evening');
    });
  });

  testWidgets('Saved looks stay out of the page', (tester) async {
    await _open(tester, saved: _withCopy(), (sheet) async {
      expect(find.byType(SavedLooks), findsNothing);
    });
  });

  testWidgets('Listen offers only what changes there', (tester) async {
    await _open(tester, before: (r) => r.listen(), (sheet) async {
      expect(find.bySemanticsLabel('Harbor'), findsOneWidget);
      expect(find.bySemanticsLabel('Brightness'), findsOneWidget);
      expect(find.bySemanticsLabel('Light or dark'), findsOneWidget);
      for (final missing in ['Smaller', 'Larger', 'Page turn', 'Customize']) {
        expect(find.bySemanticsLabel(missing), findsNothing, reason: missing);
      }
    });
  });

  testWidgets('The page changes behind the open sheet', (tester) async {
    await _open(tester, (sheet) async {
      final before = sheet.r.look.scale;
      await sheet.tour.tap('Larger');
      expect(sheet.r.look.scale, greaterThan(before));
      await sheet.tour.tap('Harbor');
      expect(sheet.r.look.theme, PageTheme.harbor);
      await sheet.tour.tap('Customize');
      await sheet.tour.tap('Bold');
      expect(sheet.r.look.bold, isNot(PageTheme.harbor.bold));
      expect(find.textContaining('%'), findsNothing);
      await sheet.tour.tap('Reset theme');
      expect(sheet.r.look.bold, PageTheme.harbor.bold);
      expect(find.byType(ThemesSheet), findsOneWidget);
    });
  });

  testWidgets('The letters stop at the largest size', (tester) async {
    await _open(tester, (sheet) async {
      for (var i = 0; i < SizeSteps.page.stops.length; i++) {
        await sheet.tour.tap('Larger');
      }
      expect(sheet.r.look.scale, SizeSteps.page.stops.last);
      expect(
        tester
            .getSemantics(find.bySemanticsLabel('Larger'))
            .flagsCollection
            .isEnabled,
        Tristate.isFalse,
      );
    });
  });

  testWidgets("Focus's own choices take four rows", (tester) async {
    await _open(tester, before: (r) => r.mode(true), (sheet) async {
      await sheet.tour.tap('Customize');
      await tester.scrollUntilVisible(
        find.bySemanticsLabel('Pause at punctuation'),
        80,
        scrollable: find
            .descendant(
              of: find.byType(ThemesSheet),
              matching: find.byType(Scrollable),
            )
            .first,
      );
      for (final row in [
        'Letter color',
        'Lines around the word',
        'Read aloud',
      ]) {
        expect(find.text(row), findsOneWidget, reason: row);
      }
      final before = sheet.r.look.linger;
      await sheet.tour.tap('Pause at punctuation');
      expect(sheet.r.look.linger, !before);
    });
  });

  testWidgets('Sideways, the page stays beside the sheet and closes it', (
    tester,
  ) async {
    await _open(tester, screen: const Size(874, 402), (sheet) async {
      final panel = tester.getRect(
        find
            .descendant(
              of: find.byType(ThemesSheet),
              matching: find.byType(GlassSurface),
            )
            .first,
      );
      expect(panel.left, greaterThan(430));
      await tester.tapAt(const Offset(220, 200));
      await sheet.tour.settle();
      expect(find.byType(ThemesSheet), findsNothing);
    });
  });
}
