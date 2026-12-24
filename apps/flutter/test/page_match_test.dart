import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/reader/device_style.dart';
import 'package:wordperch_playground/reader/library_session.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/reader/themes/air.dart';
import 'package:wordperch_playground/reader/themes/sheet.dart';
import 'package:wordperch_playground/studio/sample_novel.dart';

import 'support/phone_tour.dart';

bool _light(WidgetTester tester) {
  final words = tester.widget<SelectableText>(
    find
        .descendant(
          of: find.byType(PageBody),
          matching: find.byType(SelectableText),
        )
        .first,
  );
  return words.style!.color!.computeLuminance() < .5;
}

Future<void> _read(
  WidgetTester tester,
  Future<void> Function(PhoneTour tour, LibrarySession session) body, {
  required String app,
  Map<String, String> saved = const {},
}) => PhoneTour.run(
  tester,
  screen: const Size(402, 874),
  novel: SampleNovel(),
  appearance: app,
  settings: saved,
  (tour) async {
    final session = tour.session;
    await tour.show(ReadingPage(session, tour.book, null));
    await tour.settle(40);
    await body(tour, session);
  },
);

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final (app, light) in [('PAPER', true), ('DARK', false)]) {
    testWidgets('a fresh phone reads in the light of a $app app', (
      tester,
    ) async {
      tester.platformDispatcher.platformBrightnessTestValue = light
          ? Brightness.dark
          : Brightness.light;
      addTearDown(tester.platformDispatcher.clearPlatformBrightnessTestValue);
      await _read(tester, app: app, (tour, session) async {
        expect(_light(tester), light);
        final r = tester.widget<PageAir>(find.byType(PageAir).first).r;
        tour.start(showThemes(tour.context, session, r));
        await tour.settle(20);
        expect(
          tester
              .getSemantics(find.bySemanticsLabel('Light or dark').last)
              .value,
          'Match app',
        );
        StyleScope.of(tour.context)!.change(
          (look) =>
              look.chooseAppearance(light ? Appearance.dark : Appearance.paper),
        );
        await tour.settle(20);
        expect(_light(tester), !light);
      });
    });
  }

  for (final (colour, app, light) in [
    ('night', 'PAPER', false),
    ('graphite', 'PAPER', false),
    ('paper', 'DARK', true),
    ('sepia', 'DARK', true),
  ]) {
    testWidgets('an earlier $colour page stays as it was in a $app app', (
      tester,
    ) async {
      await _read(tester, app: app, saved: {'reader.theme': colour}, (
        _,
        _,
      ) async {
        expect(_light(tester), light);
      });
    });
  }

  testWidgets('a book with its own page colour keeps it', (tester) async {
    late String book;
    await _read(tester, app: 'PAPER', (tour, _) async {
      book = tour.book.id;
      expect(_light(tester), isTrue);
    });
    await _read(
      tester,
      app: 'PAPER',
      saved: {'reader.theme@$book': 'night'},
      (_, _) async => expect(_light(tester), isFalse),
    );
  });
}
