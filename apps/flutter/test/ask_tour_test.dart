import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/experiments/app/destination.dart';
import 'package:wordperch_playground/experiments/app/route_host.dart';
import 'package:wordperch_playground/experiments/catalog/tours.dart';
import 'package:wordperch_playground/experiments/features/ask/companion.dart';
import 'package:wordperch_playground/experiments/playground.dart';
import 'package:wordperch_playground/experiments/presets.dart';

import 'library_test.dart' show visit, click;
import 'review_test.dart' show button, checkpoint;

void main() {
  testWidgets('Book scope centers on a tablet', (t) async {
    await checkpoint(t, Display.tablet, 'ask-17');
    expect(find.byType(Dialog), findsOneWidget);
    expect(
      t.getCenter(find.byType(Dialog)).dx,
      closeTo(Display.tablet.w / 2, 1),
    );
    await click(t, 'Cancel');
    expect(find.byType(Dialog), findsNothing);
  });
  testWidgets('Book scope stays a bottom sheet on a phone', (t) async {
    await checkpoint(t, Display.phone, 'ask-17');
    expect(find.byType(BottomSheet), findsOneWidget);
  });
  testWidgets(
    'TV history handoff stays on the private phone even before resize',
    (t) async {
      await checkpoint(t, Display.tv, 'ask-53');
      expect(frameFor(Display.tv, 'ask-53'), Display.phone);
      expect(find.text('All chats'), findsOneWidget);
      expect(find.text('Recent chats'), findsNothing);
      expect(
        t.getTopLeft(button('Mara and the key')).dy,
        lessThan(t.getTopLeft(button('Remembering what you read')).dy),
      );
      await t.enterText(
        find.descendant(
          of: find.byType(Drawer),
          matching: find.byType(TextField),
        ),
        'harbour',
      );
      await t.pumpAndSettle();
      expect(find.text('Search results'), findsOneWidget);
      expect(find.text('The harbour map'), findsOneWidget);
      await click(t, 'Close history');
      expect(find.text('Search results'), findsNothing);
      expect(find.text('A memory cue'), findsOneWidget);
    },
  );
  testWidgets(
    'phone history opens on swipe and returns to a selected conversation',
    (t) async {
      await checkpoint(t, Display.phone, 'ask-00');
      await t.dragFrom(const Offset(3, 320), const Offset(325, 0));
      await t.pumpAndSettle();
      expect(button('All chats'), findsOneWidget);
      await click(t, 'Archived');
      expect(find.text('No matching chats'), findsOneWidget);
      await click(t, 'All chats');
      await click(t, 'Mara and the key');
      expect(button('Close history'), findsNothing);
      expect(button('Back'), findsWidgets);
    },
  );

  testWidgets('TV opens the remote book grid with My library focused', (
    t,
  ) async {
    await checkpoint(t, Display.tv, 'ask-17');
    final grid = t.widget<GridView>(find.byType(GridView).last);
    expect(
      (grid.gridDelegate as SliverGridDelegateWithFixedCrossAxisCount)
          .crossAxisCount,
      6,
    );
    expect(find.text('Search title or author'), findsNothing);
    await t.sendKeyEvent(LogicalKeyboardKey.select);
    await t.pumpAndSettle();
    expect(find.byType(GridView), findsNothing);
    expect(find.text('My library'), findsWidgets);
  });

  testWidgets(
    'TV selects two books using remote keys and confirms the selection',
    (t) async {
      await checkpoint(t, Display.tv, 'ask-17');
      Future<void> key(LogicalKeyboardKey event) async {
        await t.sendKeyEvent(event);
        await t.pumpAndSettle();
      }

      await key(LogicalKeyboardKey.arrowRight);
      await key(LogicalKeyboardKey.select);
      expect(button('Select one book'), findsOneWidget);
      await key(LogicalKeyboardKey.arrowDown);
      await key(LogicalKeyboardKey.select);
      expect(button('Use this book'), findsOneWidget);
      await key(LogicalKeyboardKey.arrowLeft);
      await key(LogicalKeyboardKey.select);
      expect(button('Use 2 books'), findsOneWidget);
      await key(LogicalKeyboardKey.arrowRight);
      await key(LogicalKeyboardKey.arrowUp);
      await key(LogicalKeyboardKey.select);
      expect(find.byType(GridView), findsNothing);
    },
  );

  testWidgets(
    'a passage picker follows the reading list and attaches in one tap',
    (t) async {
      await checkpoint(t, Display.phone, 'ask-48');
      expect(button('The River Gate · Ch. 7'), findsOneWidget);
      expect(button('The Last Light · Ch. 1'), findsOneWidget);
      expect(button('A World of Tides · Ch. 1'), findsOneWidget);
      expect(button('Signal Fire · Ch. 1'), findsOneWidget);
      expect(button('The River Gate · Ch. 1'), findsNothing);
      await t.enterText(find.byType(TextField).last, 'tide lines');
      await t.pumpAndSettle();
      expect(button('The Last Light · Ch. 1'), findsNothing);
      await click(t, 'The River Gate · Ch. 7');
      expect(find.text('Search passages'), findsNothing);
      expect(find.textContaining('The River Gate · Ch. 7'), findsWidgets);
      await click(t, 'Remove The River Gate · Ch. 7');
      expect(find.textContaining('The River Gate · Ch. 7'), findsNothing);
    },
  );

  test('only approved question can cross the remote boundary, once', () {
    final s = RemoteSession()
      ..draft = 'Private'
      ..review();
    expect(s.preview, isNull);
    s.connected = true;
    s.review();
    s.draft = 'Updated';
    expect(s.consume(), isNull);
    s.review();
    expect(s.consume(), 'Updated');
    expect(s.consume(), isNull);
    s.draft = 'Sensitive';
    s.review();
    s.disconnect();
    expect(s.consume(), isNull);
    expect(s.draft, isEmpty);
  });
  test('all five scripts preserve TV privacy and device transitions', () {
    expect(askStops.length, 55);
    expect(askStops.map((s) => s.$1).toSet(), hasLength(5));
    expect(frameFor(Display.tv, 'ask-27'), Display.phone);
    expect(frameFor(Display.mini, 'ask-33'), Display.phone);
    expect(frameFor(Display.pad, 'ask-36'), Display.tv);
    expect(frameFor(Display.tv, 'ask-40'), Display.tablet);
    expect(frameFor(Display.tv, 'ask-41'), Display.tv);
  });
  for (final d in Display.values) {
    testWidgets('${d.name} Ask checkpoints and direct panels fit', (t) async {
      t.view.devicePixelRatio = 1;
      addTearDown(t.view.resetPhysicalSize);
      addTearDown(t.view.resetDevicePixelRatio);
      for (final id in [
        ...tours.keys.where((name) => name.startsWith('ask-')),
        for (final p in Destination.values)
          if (p.area == Area.chat || p == Destination.sceneHandoff) p.name,
      ]) {
        final frame = frameFor(d, id);
        t.view.physicalSize = Size(frame.w, frame.h);
        await t.pumpWidget(
          Playground(
            d,
            Scene.home,
            target: reviewLinks[id],
            checkpoint: id,
            key: UniqueKey(),
            still: true,
          ),
        );
        await t.pumpAndSettle();
        expect(t.takeException(), isNull, reason: '${d.name} $id');
        if (id == 'ask-24') {
          expect(find.textContaining('Try again.'), findsOneWidget);
        }
        if (id == 'ask-27') expect(button('Save'), findsOneWidget);
        if (id == 'ask-51') expect(button('Retry'), findsOneWidget);
        if (id == 'sceneModels') expect(button('All models'), findsOneWidget);
      }
    });
  }
  testWidgets('shared screen can discard the voice conversation', (t) async {
    await visit(t, Display.tv, Destination.scenePair);
    await click(t, 'Preview phone connection');
    await click(t, 'Talk on phone');
    await click(t, 'Show answer');
    await click(t, 'Interrupt');
    await click(t, 'Mute');
    expect(button('Show answer'), findsNothing);
    await click(t, 'Unmute');
    await click(t, 'End voice');
    await click(t, 'Discard');
    expect(button('Talk on phone'), findsOneWidget);
  });
}
