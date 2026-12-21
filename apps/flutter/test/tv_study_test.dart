import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/reader/study/book_intro.dart';
import 'package:wordperch_playground/reader/study/tv_option.dart';
import 'package:wordperch_playground/studio/library.dart';

import 'review_test.dart' show button;

Future<void> openBookStudy(WidgetTester t) async {
  t.view.devicePixelRatio = 1;
  t.view.physicalSize = const Size(1920, 1080);
  addTearDown(t.view.reset);
  final api = StudioLibrary('missing').open(tv: true);
  addTearDown(api.close);
  await t.pumpWidget(
    ReaderApplication(api, browser: true, startPath: const ['ask', 'test']),
  );
  await t.pumpAndSettle();
}

Future<void> press(WidgetTester t, LogicalKeyboardKey key) async {
  await t.sendKeyEvent(key);
  await t.pumpAndSettle();
}

void main() {
  setUpAll(() async {
    for (final font in ['Inter', 'Newsreader']) {
      await (FontLoader(
        font,
      )..addFont(rootBundle.load('assets/${font.toLowerCase()}.ttf'))).load();
    }
  });
  testWidgets(
    'TV recap keeps the book beside its choices and opens by remote',
    (t) async {
      await openBookStudy(t);
      final intro = find.byType(StudyBookIntro);
      expect(intro, findsOneWidget);
      await press(t, LogicalKeyboardKey.select);
      final choices = find.byType(TvStudyOption);
      expect(choices, findsWidgets);
      expect(t.getRect(intro).right, lessThan(t.getRect(choices.first).left));
      expect(button('Recap').hitTestable(), findsOneWidget);
      await press(t, LogicalKeyboardKey.select);
      expect(button('Read passage').hitTestable(), findsOneWidget);
      expect(button('Quiz me').hitTestable(), findsOneWidget);
      await t.pumpWidget(const SizedBox());
    },
  );
  testWidgets(
    'TV quiz preserves the question position and returns focus to Next',
    (t) async {
      await openBookStudy(t);
      await press(t, LogicalKeyboardKey.arrowRight);
      await press(t, LogicalKeyboardKey.select);
      final prompt = find.text('What is Mara tracing on the map?');
      final pos = t.getTopLeft(prompt);
      final first = t.getRect(button('Tide lines'));
      expect(first.height, greaterThanOrEqualTo(90));
      expect(first.left, greaterThan(t.getRect(prompt).right));
      await press(t, LogicalKeyboardKey.arrowDown);
      await press(t, LogicalKeyboardKey.select);
      expect(find.text('Not quite'), findsOneWidget);
      expect(t.getTopLeft(prompt), pos);
      expect(button('Next question').hitTestable(), findsOneWidget);
      await press(t, LogicalKeyboardKey.select);
      for (final (i, moves) in [1, 2, 1, 0].indexed) {
        expect(find.text('${i + 2} of 5'), findsOneWidget);
        for (var n = 0; n < moves; n++) {
          await press(t, LogicalKeyboardKey.arrowDown);
        }
        await press(t, LogicalKeyboardKey.select);
        expect(find.text('Correct'), findsOneWidget);
        await press(t, LogicalKeyboardKey.select);
      }
      expect(button('Done').hitTestable(), findsOneWidget);
      expect(button('Another round').hitTestable(), findsOneWidget);
      await t.pumpWidget(const SizedBox());
    },
  );
}
