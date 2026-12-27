import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/ui/cover_tint.dart';
import 'package:wordperch_playground/ui/silk_light.dart';

void main() {
  const page = Key('page');

  Future<void> open(WidgetTester tester, {bool still = false}) async {
    await tester.runAsync(
      () => ui.FragmentProgram.fromAsset('shaders/silk.frag'),
    );
    await tester.pumpWidget(
      MediaQuery.fromView(
        view: tester.view,
        child: RepaintBoundary(
          key: page,
          child: SilkLight(
            const CoverTint(Color(0xff4f7fb8), Color(0xff4d8f86), false),
            canvas: const Color(0xff161618),
            still: still,
          ),
        ),
      ),
    );
    await tester.runAsync(() => Future<void>.delayed(Duration.zero));
    for (var i = 0; i < 60; i++) {
      await tester.pump(const Duration(milliseconds: 16));
    }
  }

  Future<List<int>> seen(WidgetTester tester) async {
    final drawn = tester.renderObject<RenderRepaintBoundary>(find.byKey(page));
    return (await tester.runAsync(() async {
      final image = await drawn.toImage();
      final pixels = await image.toByteData();
      image.dispose();
      return pixels!.buffer.asUint8List().toList();
    }))!;
  }

  testWidgets('the light moves while frames are on time', (tester) async {
    await open(tester);
    final before = await seen(tester);
    await tester.pump(const Duration(milliseconds: 50));
    expect(await seen(tester), isNot(before));
    expect(tester.binding.hasScheduledFrame, isTrue);
  });

  testWidgets('a held light looks like one drawn at full size', (tester) async {
    await open(tester, still: true);
    final held = await seen(tester);
    await tester.pumpWidget(const SizedBox());
    tester.platformDispatcher.accessibilityFeaturesTestValue =
        const FakeAccessibilityFeatures(disableAnimations: true);
    addTearDown(tester.platformDispatcher.clearAccessibilityFeaturesTestValue);
    await open(tester);
    final whole = await seen(tester);
    var furthest = 0;
    for (var i = 0; i < held.length; i++) {
      furthest = math.max(furthest, (held[i] - whole[i]).abs());
    }
    expect(furthest, lessThan(12));
  });

  testWidgets('a held light shows the same picture and asks for no frames', (
    tester,
  ) async {
    await open(tester, still: true);
    expect(tester.binding.hasScheduledFrame, isFalse);
    final held = await seen(tester);
    expect(held.toSet().length, greaterThan(20));
    await tester.pump(const Duration(seconds: 2));
    expect(await seen(tester), held);
  });
}
