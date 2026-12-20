import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:flutter/material.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/kit.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/device_style.dart';
import 'package:wordperch_playground/studio/components.dart';
import 'package:wordperch_playground/ui/adaptive.dart';

void main() {
  testWidgets('The production kit can change and restore its actual pixels', (
    t,
  ) async {
    final settings = await ReadingSettings.open(
      null,
      read: (_) async => {},
      write: (_) async {},
    );
    final style = DeviceStyle(settings);
    addTearDown(style.dispose);
    final canvas = GlobalKey();
    Future<Uint8List> pixels(Appearance mode) async {
      settings.chooseAppearance(mode);
      await t.pumpWidget(
        RepaintBoundary(key: canvas, child: Components(style)),
      );
      await t.pumpAndSettle();
      final boundary =
          canvas.currentContext!.findRenderObject()! as RenderRepaintBoundary;
      return (await t.runAsync(() async {
        final image = await boundary.toImage();
        try {
          final bytes = await image.toByteData(format: ui.ImageByteFormat.png);
          return bytes!.buffer.asUint8List();
        } finally {
          image.dispose();
        }
      }))!;
    }

    final initial = await pixels(Appearance.dark);
    expect(await pixels(Appearance.paper), isNot(orderedEquals(initial)));
    expect(await pixels(Appearance.dark), orderedEquals(initial));
  });

  testWidgets(
    'All Studio presets retain labelled controls at 150% with motion disabled',
    (t) async {
      final settings = await ReadingSettings.open(
        null,
        read: (_) async => {},
        write: (_) async {},
      );
      final style = DeviceStyle(settings);
      addTearDown(style.dispose);
      t.view.devicePixelRatio = 1;
      addTearDown(t.view.reset);
      for (final display in Display.values) {
        final size = Size(display.w, display.h);
        t.view.physicalSize = size;
        final safe = EdgeInsets.fromLTRB(
          display.side,
          display.top,
          display.side,
          display.bottom,
        );
        await t.pumpWidget(
          MediaQuery(
            data: MediaQueryData(
              size: size,
              disableAnimations: true,
              padding: safe,
              viewPadding: safe,
              textScaler: const TextScaler.linear(1.5),
            ),
            child: DisplayScope(
              display.couch,
              child: Components(style, key: ValueKey(display.name)),
            ),
          ),
        );
        await t.pumpAndSettle();
        final button = find.bySemanticsLabel('Play').first;
        expect(
          Tones.of(t.element(button)),
          display.touchTools ? Tones.phoneDark : Tones.dark,
          reason: display.name,
        );
        final bounds = t.getRect(button);
        expect(bounds.left, greaterThanOrEqualTo(display.side));
        expect(bounds.top, greaterThanOrEqualTo(display.top));
        expect(bounds.right, lessThanOrEqualTo(size.width - display.side));
        expect(motion(t.element(button), 350), Duration.zero);
        await t.tap(button);
        await t.pumpAndSettle();
        expect(find.bySemanticsLabel('Pause'), findsWidgets);
        expect(t.takeException(), isNull, reason: display.name);
      }
    },
  );
}
