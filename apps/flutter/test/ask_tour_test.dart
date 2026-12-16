import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/app/destination.dart';
import 'package:wordperch_playground/app/route_host.dart';
import 'package:wordperch_playground/catalog/tours.dart';
import 'package:wordperch_playground/features/ask/companion.dart';
import 'package:wordperch_playground/playground.dart';
import 'package:wordperch_playground/presets.dart';
import 'library_test.dart' show visit, click;
import 'review_test.dart' show button;

void main() {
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
