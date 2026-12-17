import 'package:wordperch_playground/app/route_host.dart';
import 'package:appflowy_editor/appflowy_editor.dart' as af;
import 'package:wordperch_playground/features/notebook/document_view.dart';
import 'package:wordperch_playground/features/notebook/paper.dart';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/books.dart';
import 'package:wordperch_playground/kit.dart';
import 'package:wordperch_playground/playground.dart';
import 'package:wordperch_playground/presets.dart';

Finder button(String name) =>
    find.byWidgetPredicate((w) => w is Press && w.name == name);
Future<void> start(
  WidgetTester t,
  Display preset,
  Scene s, {
  bool still = false,
}) async {
  final d = preset.forScene(s);
  t.view.devicePixelRatio = 1;
  t.view.physicalSize = Size(d.w, d.h);
  addTearDown(t.view.resetPhysicalSize);
  addTearDown(t.view.resetDevicePixelRatio);
  await t.pumpWidget(Playground(preset, s, still: still, key: UniqueKey()));
  await t.pump(const Duration(milliseconds: 52));
}

Future<void> checkpoint(WidgetTester t, Display d, String id) async {
  t.view.devicePixelRatio = 1;
  t.view.physicalSize = Size(d.w, d.h);
  addTearDown(t.view.resetPhysicalSize);
  addTearDown(t.view.resetDevicePixelRatio);
  await t.pumpWidget(
    Playground(
      d,
      Scene.home,
      target: reviewLinks[id],
      checkpoint: id,
      still: true,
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

  for (final d in Display.values) {
    for (final s in Scene.values) {
      testWidgets('${d.name} ${s.name} fits the Kotlin preset', (t) async {
        await start(t, d, s);
        expect(t.takeException(), isNull);
        expect(
          find.text(switch (s) {
            Scene.home || Scene.details || Scene.ask => 'The River Gate',
            Scene.reader => 'Mara',
            Scene.playing => 'sounded',
            Scene.answer => reply,
            Scene.notes => 'Notebook',
            Scene.blank => 'Untitled',
          }, findRichText: true),
          findsWidgets,
        );
        if (s == Scene.playing) {
          final bar = t.getRect(find.byType(LinearProgressIndicator));
          // Dimensions in the Kotlin FocusPreview, before the rounded stroke caps.
          final width = switch (d.name) {
            'phone' => 370.0,
            'small' => 328.0,
            'compact' => 560.0,
            'tv' => 1000.0,
            _ => 660.0,
          };
          final bottom = switch (d.name) {
            'landscape' => 32.0,
            'mini' => 36.0,
            'tv' => 98.0,
            _ => d.bottom + 24,
          };
          expect(
            bar,
            Rect.fromCenter(
              center: Offset(d.w / 2, d.h - bottom - (d.couch ? 2 : 1)),
              width: width,
              height: d.couch ? 4 : 2,
            ),
          );
        }
        if (s == Scene.blank) {
          expect(
            find.text('Write a thought…', findRichText: true),
            findsOneWidget,
          );
        }
        await t.pumpWidget(const SizedBox());
      });
    }
    testWidgets('${d.name} Home to details, adjust speed and pause', (t) async {
      await start(t, d, Scene.home);
      for (final name in ['Details', 'Resume', 'Faster']) {
        await t.tap(button(name));
        await t.pumpAndSettle();
      }
      expect(find.text('375'), findsOneWidget);
      await t.tap(button('Play'));
      await t.pump(const Duration(milliseconds: 350));
      expect(button('Faster'), findsNothing);
      await t.tapAt(t.getCenter(find.byType(Scaffold)));
      await t.pumpAndSettle();
      expect(button('Faster'), findsOneWidget);
    });
    testWidgets('${d.name} edits an independent multiline note', (t) async {
      await start(t, d, Scene.blank, still: true);
      final fields = find.byType(TextField);
      await t.enterText(fields.first, 'Crossing');
      final doc = t.widget<DocumentView>(find.byType(DocumentView)).note;
      final state = t
          .widget<af.AppFlowyEditor>(find.byType(af.AppFlowyEditor))
          .editorState;
      await state.apply(
        state.transaction
          ..insertText(state.document.root.children.first, 0, 'one')
          ..insertNodes(
            [1],
            [af.paragraphNode(text: 'two'), af.paragraphNode(text: 'three')],
          ),
      );
      await t.pumpAndSettle();
      expect(doc.body.text, 'one\ntwo\nthree');
      expect(find.text('Write a thought…', findRichText: true), findsNothing);
      expect(find.text('three', findRichText: true), findsWidgets);
      await t.tap(button('Insert'));
      await t.pumpAndSettle();
      await t.tap(button('Book passage'));
      await t.pumpAndSettle();
      expect(
        doc.manuscript.content.parts
            .singleWhere((b) => b.kind == BlockKind.passage)
            .content,
        contains('Mara traced'),
      );
    });
  }
  testWidgets('Remote arrows and Select reach Details and Resume', (t) async {
    await start(t, Display.tv, Scene.home);
    await t.pumpAndSettle();
    await t.sendKeyEvent(LogicalKeyboardKey.arrowRight);
    await t.pumpAndSettle();
    await t.sendKeyEvent(LogicalKeyboardKey.select);
    await t.pumpAndSettle();
    expect(button('The crossing'), findsOneWidget);
    await t.sendKeyEvent(LogicalKeyboardKey.enter);
    await t.pumpAndSettle();
    expect(button('Play'), findsOneWidget);
  });
  testWidgets('Ask accepts a question, shows a source and saves it', (t) async {
    await start(t, Display.web, Scene.ask);
    await t.enterText(find.byType(TextField), question);
    await t.pump();
    await t.tap(button('Send'));
    await t.pumpAndSettle();
    await t.tap(button('Chapter 6  ·  The river gate'));
    await t.pumpAndSettle();
    expect(find.text(quote), findsOneWidget);
    await t.tap(button('Close'));
    await t.pumpAndSettle();
    await t.tap(button('Save to Notebook'));
    await t.pumpAndSettle();
    expect(find.text(question), findsWidgets);
  });

  testWidgets('Voice sample opens deliberately, with motion disabled', (
    t,
  ) async {
    await start(t, Display.phone, Scene.ask, still: true);
    expect(find.text('Voice sample  ·  Mic off'), findsNothing);
    await t.tap(button('Start voice'));
    await t.pumpAndSettle();
    expect(find.text('Voice sample  ·  Mic off'), findsOneWidget);
    await t.tap(button('Show answer'));
    await t.pumpAndSettle();
    expect(find.text(reply), findsOneWidget);
  });
  testWidgets(
    'Change to a library question and save it without a negative book index',
    (t) async {
      await start(t, Display.web, Scene.ask);
      await t.tap(button('Through Chapter 7'));
      await t.pumpAndSettle();
      await t.tap(button('My library'));
      await t.pumpAndSettle();
      await t.enterText(find.byType(TextField), 'What connects them?');
      await t.pump();
      await t.tap(button('Send'));
      await t.pumpAndSettle();
      await t.tap(button('Save to Notebook'));
      await t.pumpAndSettle();
      expect(find.text('What connects them?'), findsWidgets);
    },
  );
  testWidgets('Notebook rail and document are independent', (t) async {
    await start(t, Display.tablet, Scene.notes);
    await t.tap(button('Open note A map that tells time'));
    await t.pumpAndSettle();
    await t.tap(button('Toggle sidebar'));
    await t.pumpAndSettle();
    expect(button('Open note A promise kept'), findsNothing);
    expect(find.text('A map that tells time'), findsOneWidget);
  });
  testWidgets('Private notes stay on the phone frame', (t) async {
    await start(t, Display.tv, Scene.notes, still: true);
    expect(find.byType(TextField), findsNothing);
    await t.tap(button('Open privately'));
    t.view.physicalSize = Size(Display.phone.w, Display.phone.h);
    await t.pumpAndSettle();
    expect(find.text('Untitled'), findsOneWidget);
    await t.enterText(find.byType(TextField).last, 'On my phone');
    await t.tap(button('Done'));
    t.view.physicalSize = Size(Display.tv.w, Display.tv.h);
    await t.pumpAndSettle();
    expect(find.text('On my phone'), findsNothing);
    expect(button('Open privately'), findsOneWidget);
  });
  testWidgets('Player returns from page mode and keeps its place', (t) async {
    await start(t, Display.phone, Scene.reader);
    await t.tap(button('Next sentence'));
    await t.pumpAndSettle();
    await t.tap(button('Focus'));
    await t.pumpAndSettle();
    await t.tap(button('Page'));
    await t.pumpAndSettle();
    expect(find.text(crossing), findsOneWidget);
    await t.tap(button('Page'));
    await t.pumpAndSettle();
    await t.tap(button('Focus'));
    await t.pumpAndSettle();
    expect(find.text('The', findRichText: true), findsOneWidget);
  });
}
