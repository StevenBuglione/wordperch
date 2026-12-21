import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/study/note_tabs.dart';
import 'package:wordperch_playground/studio/library.dart';
import 'package:wordperch_playground/studio/sample_books.dart';
import 'package:wordperch_playground/studio/writing_review.dart';
import 'package:wordperch_playground/ui/editor/manuscript_view.dart';

import 'library_test.dart' show click;
import 'review_test.dart' show button;

Future<void> openEditor(WidgetTester t) async {
  const d = Display.phone;
  t.view.devicePixelRatio = 1;
  t.view.physicalSize = Size(d.w, d.h);
  t.view.padding = FakeViewPadding(top: d.top, bottom: d.bottom);
  addTearDown(t.view.reset);
  final api = StudioLibrary('missing').open(tv: false);
  addTearDown(api.close);
  await t.pumpWidget(
    ReaderApplication(api, browser: true, startPath: const ['notebook']),
  );
  await t.pumpAndSettle();
  await click(t, 'The missing bridge The River Gate');
  await click(t, 'Edit note');
}

void main() {
  testWidgets(
    'Edit, undo, redo, check versions and return to the exact source',
    (t) async {
      await openEditor(t);
      expect(find.byType(NoteTabs), findsNothing);
      final buffer = t
          .widget<ManuscriptView>(find.byType(ManuscriptView))
          .buffer;
      final original = buffer.projection.text;
      expect(button('Undo'), findsNothing);
      buffer.select(0, 2);
      await t.pumpAndSettle();
      expect(buffer.state.selection?.isSingle, isFalse);
      await buffer.replacePlain(revisedNote, revisedNote.length);
      await t.pumpAndSettle();
      await click(t, 'Undo');
      expect(buffer.projection.text, original);
      await click(t, 'Redo');
      expect(buffer.projection.text, revisedNote);
      await t.tap(find.widgetWithText(TextButton, 'Save'));
      await t.pumpAndSettle();
      expect(find.text(revisionText), findsOneWidget);
      await click(t, 'Note history');
      expect(find.text(revisedNote), findsOneWidget);
      expect(find.text(original), findsOneWidget);
      await click(t, 'Restore version 2');
      await t.tap(find.text('Cancel'));
      await t.pumpAndSettle();
      await click(t, 'Back');
      await click(t, 'Read passage');
      final r = t.widget<PageBody>(find.byType(PageBody)).reader;
      final range = r.citedRange!;
      expect(r.text.substring(range.start, range.end), fixtureBooks.first.line);
      await click(t, 'Close book');
      expect(find.text(revisionText), findsOneWidget);
      await click(t, 'Note history');
      await click(t, 'Restore version 2');
      await t.tap(find.text('Restore'));
      await t.pumpAndSettle();
      await click(t, 'Edit note');
      expect(
        t
            .widget<ManuscriptView>(find.byType(ManuscriptView))
            .buffer
            .projection
            .text,
        original,
      );
      await t.pumpWidget(const SizedBox.shrink());
    },
    semanticsEnabled: false,
  );
  testWidgets(
    'Keep writing retains the draft and a second dismissal can discard it',
    (t) async {
      await openEditor(t);
      final buffer = t
          .widget<ManuscriptView>(find.byType(ManuscriptView))
          .buffer;
      await buffer.replacePlain('Unfinished', 10);
      await t.pumpAndSettle();
      await click(t, 'Close');
      await t.tap(find.text('Keep writing'));
      await t.pumpAndSettle();
      expect(buffer.projection.text, 'Unfinished');
      await t.binding.handlePopRoute();
      await t.pumpAndSettle();
      await t.tap(find.text('Discard'));
      await t.pumpAndSettle();
      expect(button('Edit note'), findsOneWidget);
      expect(find.text('Unfinished'), findsNothing);
      await t.pumpWidget(const SizedBox.shrink());
    },
    semanticsEnabled: false,
  );
  testWidgets(
    'Large text with keyboard open scales the document and retains actions',
    (t) async {
      t.platformDispatcher.textScaleFactorTestValue = 2;
      addTearDown(t.platformDispatcher.clearTextScaleFactorTestValue);
      await openEditor(t);
      t.view.viewInsets = const FakeViewPadding(bottom: 330);
      await t.pumpAndSettle();
      final buffer = t
          .widget<ManuscriptView>(find.byType(ManuscriptView))
          .buffer;
      expect(buffer.state.editorStyle.textScaleFactor, 2);
      await buffer.replacePlain('First line\nSecond line', 22);
      await t.pumpAndSettle();
      expect(button('Undo').hitTestable(), findsOneWidget);
      expect(find.text('Save').hitTestable(), findsOneWidget);
      await click(t, 'Note options');
      await click(t, 'Version history');
      expect(find.textContaining('Save this note'), findsWidgets);
      expect(buffer.projection.text, 'First line\nSecond line');
      await t.pumpWidget(const SizedBox.shrink());
    },
    semanticsEnabled: false,
  );
  testWidgets(
    'Flashcard undo targets the focused question without changing the answer',
    (t) async {
      await openEditor(t);
      await t.tap(find.widgetWithText(Tab, 'Flashcard'));
      await t.pumpAndSettle();
      final prompt = find.byType(TextField).first;
      final initial = t.widget<TextField>(prompt).controller!.text;
      final buffer = t
          .widget<ManuscriptView>(find.byType(ManuscriptView))
          .buffer;
      final answer = buffer.projection.text;
      await t.tap(prompt);
      await t.pumpAndSettle();
      await t.pump(const Duration(milliseconds: 600));
      await t.enterText(prompt, 'Which map?');
      await t.pump(const Duration(milliseconds: 600));
      await t.pumpAndSettle();
      await click(t, 'Undo');
      expect(t.widget<TextField>(prompt).controller!.text, initial);
      expect(buffer.projection.text, answer);
      await click(t, 'Redo');
      expect(t.widget<TextField>(prompt).controller!.text, 'Which map?');
      await t.pumpWidget(const SizedBox.shrink());
    },
    semanticsEnabled: false,
  );
}
