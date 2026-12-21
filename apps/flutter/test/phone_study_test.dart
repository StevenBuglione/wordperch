import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/study.dart';
import 'package:wordperch_playground/domain/reader_citation.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/reader/artwork.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/study/book_intro.dart';
import 'package:wordperch_playground/reader/study/phone_moment.dart';
import 'package:wordperch_playground/reader/study/phone_page.dart';
import 'package:wordperch_playground/reader/study/phone_quiz.dart';
import 'package:wordperch_playground/studio/library.dart';
import 'package:wordperch_playground/studio/sample_chapter.dart';

import 'display_window.dart';
import 'library_test.dart' show click;
import 'review_test.dart' show button;

Future<void> openStudy(WidgetTester t, [Display d = Display.phone]) async {
  t.view.devicePixelRatio = 1;
  t.view.physicalSize = Size(d.w, d.h);
  t.view.padding = FakeViewPadding(top: d.top, bottom: d.bottom);
  addTearDown(t.view.reset);
  final api = StudioLibrary('missing').open(tv: false);
  addTearDown(api.close);
  await t.pumpWidget(
    presetWindow(
      d,
      ReaderApplication(api, browser: true, startPath: const ['ask', 'test']),
    ),
  );
  await t.pumpAndSettle();
}

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  setUpAll(() async {
    for (final font in ['Inter', 'Newsreader']) {
      await (FontLoader(
        font,
      )..addFont(rootBundle.load('assets/${font.toLowerCase()}.ttf'))).load();
    }
  });

  test(
    'All three quiz lengths grade and restore independently of the recap',
    () async {
      final api = StudioLibrary('standard').open(tv: false);
      addTearDown(api.close);
      final study = Study(api, 'u', 'test');
      final recap = study.start();
      final first = await recap.read({
        'mode': 'recap',
        'choice': 'source',
        'depth': 'standard',
      });
      expect(first.sources, hasLength(3));
      for (final n in [3, 5, 10]) {
        final run = study.start();
        final page = await run.read({
          'mode': 'quiz',
          'choice': 'source',
          'count': n,
        });
        expect(page.questions, hasLength(n));
        expect(checkedStudy(page), isTrue);
        for (final (i, q) in page.questions.indexed) {
          final picks = (q['correct'] as List).cast<int>();
          final graded = await study.grade(
            page.session!,
            i,
            i == 0 ? [1] : picks,
          );
          expect(graded.results.last, i > 0);
        }
        final restored = await study.restore(
          run.plan!.forReturn(),
          quiz: page.session,
        );
        expect(restored.results, [false, ...List.filled(n - 1, true)]);
      }
      expect(
        (await study.restore(recap.plan!.forReturn())).sources,
        first.sources,
      );
    },
  );
  test(
    'Brief, story, detailed and character views keep their own evidence',
    () async {
      final api = StudioLibrary('missing').open(tv: false);
      addTearDown(api.close);
      final study = Study(api, 'u', 'test');
      for (final (depth, person, total) in [
        ('quick', null, 2),
        ('standard', null, 3),
        ('deep', null, 5),
        ('standard', 'Jory', 1),
      ]) {
        final page = await study.start().read({
          'mode': 'recap',
          'depth': depth,
          'person': ?person,
          'choice': 'source',
        });
        expect(checkedStudy(page), isTrue);
        expect(page.sources, hasLength(total));
        if (person != null) expect(page.sources.single['quote'], ferryLine);
      }
    },
  );
  testWidgets('Portrait study keeps the book, controls and source in reach', (
    t,
  ) async {
    await openStudy(t);
    await click(t, 'Catch me up');
    final jacket = find.byType(BookCover);
    final header = t.getRect(jacket);
    expect(header.height, lessThanOrEqualTo(44));
    await click(t, 'This chapter');
    await click(t, 'Recap');
    final play = button('Listen to recap');
    final start = t.getCenter(play);
    await click(t, 'Change narration speed');
    await click(t, '1.5×');
    expect(find.text('1.5×'), findsOneWidget);
    expect(t.getCenter(play), start);
    await click(t, 'Sources only');
    expect(
      find.text(
        'View passages and practice questions directly from your book.',
      ),
      findsOneWidget,
    );
    await t.binding.handlePopRoute();
    await t.pumpAndSettle();
    expect(t.getCenter(play), start);
    expect(start.dx, closeTo(Display.phone.w / 2, .5));
    for (var at = 1; at <= 3; at++) {
      if (at > 1) {
        await t.tap(find.byTooltip('Next moment'));
        await t.pumpAndSettle();
      }
      expect(t.getRect(jacket), header);
      expect(t.getCenter(play), start);
      expect(find.text('$at / 3'), findsOneWidget);
      expect(button('Read passage').hitTestable(), findsOneWidget);
      expect(button('Quiz me').hitTestable(), findsOneWidget);
      expect(find.byType(PassageInset), findsOneWidget);
    }
    await click(t, 'Quiz me');
    expect(t.getRect(jacket), header);
    await click(t, 'Ferry routes');
    expect(t.getRect(jacket), header);
    expect(button('Next question').hitTestable(), findsOneWidget);
    expect(find.byType(PassageInset), findsOneWidget);
    final title = find.text('Quick quiz');
    final baseline = t.getRect(title);
    await t.tap(button('Next question'));
    await t.pump();
    await t.pump(const Duration(milliseconds: 65));
    expect(t.getRect(title), baseline);
    expect(t.getRect(jacket), header);
    expect(find.text('2 of 3'), findsOneWidget);
    await t.pumpAndSettle();
    expect(t.getRect(title), baseline);
    await t.pumpWidget(const SizedBox());
  });
  testWidgets('A committed swipe brings the next passage from the far edge', (
    t,
  ) async {
    await openStudy(t);
    await click(t, 'Catch me up');
    await click(t, 'Recap');
    expect(find.text('Up to Chapter 1'), findsOneWidget);
    expect(button('Sources only'), findsOneWidget);
    final moment = find.byType(PhoneMoment);
    final first = find.textContaining('Mara measures');
    final start = t.getTopLeft(first).dx;
    final drag = await t.startGesture(t.getCenter(moment));
    await drag.moveBy(const Offset(-26, 0));
    await drag.moveBy(const Offset(-98, 0));
    await t.pump();
    expect(t.getTopLeft(first).dx, lessThan(start));
    await drag.up();
    await t.pump();
    final next = find.textContaining('The coastline is familiar');
    expect(t.getTopLeft(next).dx, greaterThan(start));
    await t.pumpAndSettle();
    expect(t.getTopLeft(next).dx, closeTo(start, .1));
    t.platformDispatcher.accessibilityFeaturesTestValue =
        const FakeAccessibilityFeatures(disableAnimations: true);
    addTearDown(t.platformDispatcher.clearAccessibilityFeaturesTestValue);
    await t.pumpAndSettle();
    await t.tap(find.byTooltip('Previous moment'));
    await t.pump();
    expect(t.getTopLeft(first).dx, closeTo(start, .1));
    await t.pumpWidget(const SizedBox());
  });
  testWidgets(
    'Cancelled swipes, boundaries and a cited passage preserve the recap',
    (t) async {
      await openStudy(t);
      await click(t, 'Catch me up');
      await click(t, 'Recap');
      final moment = find.byType(PhoneMoment);
      int at() => t.widget<PhoneMoment>(moment).playback.cursor;
      expect(at(), 0);
      final start = t.getCenter(moment);
      final gesture = await t.startGesture(start);
      await gesture.moveBy(const Offset(-24, 0));
      await gesture.moveBy(const Offset(-94, 0));
      await t.pump();
      await gesture.cancel();
      await t.pumpAndSettle();
      expect(at(), 0);
      for (final (dx, index) in [
        (126, 0),
        (-126, 1),
        (-126, 2),
        (-126, 2),
        (126, 1),
      ]) {
        await t.dragFrom(start, Offset(dx.toDouble(), 0));
        await t.pumpAndSettle();
        expect(at(), index);
      }
      expect(t.widget<PhoneMoment>(moment).playback.playing, isFalse);
      await click(t, 'Read passage');
      final r = t.widget<PageBody>(find.byType(PageBody)).reader;
      final quote = r.citedRange!;
      expect(r.text.substring(quote.start, quote.end), riverLine);
      expect(
        r.markCitation(
          ReaderCitation('test', 'a#${quote.start}', 'Wrong text'),
        ),
        isFalse,
      );
      expect(r.citedRange, quote);
      await click(t, 'Close book');
      expect(at(), 1);
      await t.pumpWidget(const SizedBox());
    },
  );
  testWidgets(
    'At double text size grading brings the verdict into view even with motion disabled',
    (t) async {
      await openStudy(t);
      t.platformDispatcher.textScaleFactorTestValue = 2;
      t.platformDispatcher.accessibilityFeaturesTestValue =
          const FakeAccessibilityFeatures(disableAnimations: true);
      addTearDown(t.platformDispatcher.clearTextScaleFactorTestValue);
      addTearDown(t.platformDispatcher.clearAccessibilityFeaturesTestValue);
      await t.pumpAndSettle();
      await click(t, 'Quiz me');
      await click(t, 'Ferry routes');
      final verdict = t.getRect(find.text('Not quite'));
      expect(verdict.top, greaterThan(Display.phone.top));
      expect(verdict.bottom, lessThan(Display.phone.h - Display.phone.bottom));
      await click(t, 'Next question');
      expect(find.textContaining('disappeared'), findsOneWidget);
      await t.pumpWidget(const SizedBox());
    },
  );
  testWidgets(
    'A short screen shows the verdict and the complete action before advancing',
    (t) async {
      const d = Display.small;
      await openStudy(t, d);
      await click(t, 'Quiz me');
      await click(t, 'Ferry routes');
      final verdict = t.getRect(find.text('Not quite'));
      final next = t.getRect(button('Next question'));
      expect(verdict.top, greaterThan(d.top));
      expect(next.bottom, lessThanOrEqualTo(d.h - d.bottom));
      await t.tapAt(next.center);
      await t.pumpAndSettle();
      expect(find.textContaining('disappeared').hitTestable(), findsOneWidget);
      await t.pumpWidget(const SizedBox());
    },
  );
  testWidgets(
    'The small tablet shows all three choices and the full Recap action',
    (t) async {
      const d = Display.mini;
      await openStudy(t, d);
      await click(t, 'Catch me up');
      final choices = find.byType(StudyChoice);
      expect(choices, findsNWidgets(3));
      expect(t.getRect(choices.first).top, greaterThan(d.top));
      final recap = button('Recap');
      expect(t.getRect(recap).bottom, lessThanOrEqualTo(d.h - d.bottom));
      await t.tap(recap);
      await t.pumpAndSettle();
      expect(button('Read passage').hitTestable(), findsOneWidget);
      await t.pumpWidget(const SizedBox());
    },
  );
  testWidgets(
    'Recap keeps the book beside its choices and preserves selections on rotation',
    (t) async {
      await openStudy(t, Display.slate);
      await click(t, 'Catch me up');
      final intro = find.byType(StudyBookIntro);
      final choices = find.byType(StudyChoice);
      expect(t.getRect(intro).right, lessThan(t.getRect(choices.first).left));
      expect(
        t.getRect(button('Recap')).bottom,
        lessThan(Display.slate.h - Display.slate.bottom),
      );
      for (final label in ['This chapter', 'Brief', 'Jory']) {
        await t.tap(find.text(label));
        await t.pumpAndSettle();
      }
      for (final display in [Display.android, Display.slate]) {
        t.view.physicalSize = Size(display.w, display.h);
        t.view.padding = FakeViewPadding(
          top: display.top,
          bottom: display.bottom,
        );
        await t.pumpAndSettle();
        expect(t.widgetList<StudyChoice>(choices).map((item) => item.current), [
          'chapter',
          'quick',
          'Jory',
        ]);
      }
      await t.pumpWidget(const SizedBox());
    },
  );
  testWidgets(
    'A landscape quiz holds the answers in place beside the explanation',
    (t) async {
      await openStudy(t, Display.slate);
      await click(t, 'Quiz me');
      final answer = find.text('Ferry routes');
      final start = t.getRect(answer);
      await click(t, 'Ferry routes');
      expect(t.getRect(answer), start);
      expect(t.getRect(find.text('Not quite')).right, lessThan(start.left));
      expect(button('Read passage').hitTestable(), findsOneWidget);
      expect(button('Next question').hitTestable(), findsOneWidget);
      t.view.physicalSize = Size(Display.android.w, Display.android.h);
      await t.pumpAndSettle();
      expect(find.text('Not quite'), findsOneWidget);
      expect(
        t
            .widgetList<PhoneAnswer>(find.byType(PhoneAnswer))
            .singleWhere((a) => a.wrong)
            .value,
        'Ferry routes',
      );
      await click(t, 'Next question');
      expect(find.text('2 of 5'), findsOneWidget);
      await t.pumpWidget(const SizedBox());
    },
  );
  testWidgets('Change quiz length without moving choices during feedback', (
    t,
  ) async {
    await openStudy(t);
    await click(t, 'Quiz me');
    await click(t, '5 questions');
    await click(t, '3 questions');
    expect(find.text('1 of 3'), findsOneWidget);
    final choice = find.text('Ferry routes');
    final top = t.getTopLeft(choice).dy;
    await click(t, 'Ferry routes');
    expect(t.getTopLeft(choice).dy, closeTo(top, 1));
    expect(button('Next question'), findsOneWidget);
    await click(t, 'Read passage');
    await click(t, 'Close book');
    final answers = t.widgetList<PhoneAnswer>(find.byType(PhoneAnswer));
    expect(answers.singleWhere((a) => a.wrong).value, 'Ferry routes');
    expect(answers.singleWhere((a) => a.right).value, 'Tide lines');
    expect(button('Next question'), findsOneWidget);
    await t.pumpWidget(const SizedBox());
  });
}
