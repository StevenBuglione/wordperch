import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/experiments/app/destination.dart';
import 'package:wordperch_playground/experiments/app/navigation.dart';
import 'package:wordperch_playground/experiments/books.dart';
import 'package:wordperch_playground/experiments/features/notebook/document_view.dart';
import 'package:wordperch_playground/experiments/features/reader/reading_controller.dart';
import 'package:wordperch_playground/experiments/features/reader/reading_tools.dart';
import 'package:wordperch_playground/experiments/presets.dart';

import 'library_test.dart' show click, visit;
import 'review_test.dart' show button, start;

void main() {
  test('review examples restart at their own position', () {
    final data = Session();
    final nav = AppNavigation(data, report: (_) {});
    nav.reset(Scene.playing);
    data.word = 20;
    nav.reset(Scene.home, target: Destination.page);
    expect(data.word, 0);
    nav.reset(Scene.home, target: Destination.fresh);
    expect(data.reading.lastRead, isNull);
    nav.reset(Scene.home);
    expect(data.reading.lastRead, 0);
    nav.dispose();
    data.dispose();
  });
  test(
    'positions, sentence boundaries, inclusive end, bookmark and speed limits',
    () {
      final data = Session();
      final r = ReadingController(data, 0);
      r.sentence(1);
      expect(r.current, 'The');
      r.sentence(-1);
      expect(r.current, 'Mara');
      r.seek(500);
      expect(r.remaining, 0);
      expect(r.progress, 1);
      r.pace(-300);
      expect(r.wpm, 150);
      r.pace(1800);
      expect(r.wpm, 900);
      r.bookmark();
      expect(data.marked, isTrue);
      r.seek(2);
      expect(data.marked, isFalse);
      r.dispose();
      data.dispose();
    },
  );
  for (final d in Display.values) {
    testWidgets(
      '${d.name} Page → Listen → Read along → Focus preserves position and one exit',
      (t) async {
        await start(t, d, Scene.reader, still: true);
        await click(t, 'Next sentence');
        await click(t, 'Focus');
        await click(t, 'Page');
        expect(find.text('Chapter 7'), findsOneWidget);
        await click(t, 'Page');
        await click(t, 'Listen');
        final slider = t.widget<Slider>(find.byType(Slider));
        expect(
          slider.semanticFormatterCallback!(slider.value),
          startsWith('Word 18 of '),
        );
        if (!d.short) expect(find.textContaining('Word 18'), findsOneWidget);
        await click(t, 'Read along');
        expect(button('Play'), findsOneWidget);
        await click(t, 'Listen');
        await click(t, 'Focus');
        expect(find.text('The', findRichText: true), findsOneWidget);
        await click(t, 'Close reader');
        expect(button('Resume'), findsOneWidget);
      },
    );
    testWidgets('${d.name} reader controls and all lookup routes', (t) async {
      for (final route in readingTools) {
        await visit(t, d, route);
        expect(t.takeException(), isNull, reason: route.name);
        expect(button('Back'), findsOneWidget, reason: route.name);
      }
    });
  }
  testWidgets('foreground and remote keys preserve pause', (t) async {
    await start(t, Display.web, Scene.reader, still: true);
    await t.sendKeyEvent(LogicalKeyboardKey.arrowUp);
    await t.pump();
    expect(find.text('375'), findsOneWidget);
    await t.sendKeyEvent(LogicalKeyboardKey.space);
    await t.pump();
    expect(button('Play'), findsNothing);
    t.binding.handleAppLifecycleStateChanged(AppLifecycleState.inactive);
    await t.pump();
    expect(button('Play'), findsOneWidget);
    t.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
    await t.pump();
    expect(button('Play'), findsOneWidget);
  });
  testWidgets('chapters and saved passages preserve the reading position', (
    t,
  ) async {
    await start(t, Display.phone, Scene.reader, still: true);
    await click(t, 'Next sentence');
    await click(t, 'Bookmark');
    await click(t, 'Chapters');
    await click(t, '2   The harbour map');
    expect(find.text('Her', findRichText: true), findsOneWidget);
    await click(t, 'X-Ray');
    expect(button('Jory'), findsNothing);
    expect(button('How they’re connected'), findsNothing);
    expect(find.text('The lines mark the passing hours.'), findsOneWidget);
    await click(t, 'Your place');
    expect(find.text('Her', findRichText: true), findsOneWidget);
    await click(t, 'Chapters');
    await click(t, 'Bookmarks & notes');
    await click(t, 'Return to Chapter 7');
    expect(find.text('The', findRichText: true), findsOneWidget);
  });
  testWidgets('a passage can become a real editable draft', (t) async {
    await visit(t, Display.phone, Destination.page);
    await t.tap(find.text(crossing));
    await t.pumpAndSettle();
    await click(t, 'Rose');
    await click(t, 'Translate');
    await click(t, 'Spanish');
    expect(find.textContaining('Mara suivit'), findsOneWidget);
    await click(t, 'Back');
    await click(t, 'Add note');
    expect(
      t.widget<DocumentView>(find.byType(DocumentView)).note.body.text,
      contains(passage),
    );
  });
}
