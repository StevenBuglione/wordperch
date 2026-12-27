import 'dart:ui' as ui;

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/ui/cover_light.dart';
import 'package:wordperch_playground/ui/cover_wash.dart';

void main() {
  const first = ValueKey('raised'), second = ValueKey('page');

  Future<MemoryImage> cover() async {
    final recorder = ui.PictureRecorder();
    Canvas(recorder).drawRect(
      const Rect.fromLTWH(0, 0, 60, 90),
      Paint()..color = const Color(0xff2f6fae),
    );
    final image = await recorder.endRecording().toImage(60, 90);
    final bytes = await image.toByteData(format: ui.ImageByteFormat.png);
    return MemoryImage(bytes!.buffer.asUint8List());
  }

  CoverLight light(MemoryImage source, Key key, {Object subject = 'book'}) =>
      CoverLight.fromImage(
        ResizeImage(source, width: 30, policy: ResizeImagePolicy.fit),
        const Size(120, 240),
        .09,
        key: key,
        immersive: true,
        colorSource: source,
        subject: subject,
      );

  Future<void> show(WidgetTester tester, List<Widget> lights) =>
      tester.pumpWidget(
        Directionality(
          textDirection: TextDirection.ltr,
          child: Stack(children: lights),
        ),
      );

  ui.Image? drawn(WidgetTester tester, Key key) => tester
      .widget<RawImage>(
        find.descendant(of: find.byKey(key), matching: find.byType(RawImage)),
      )
      .image;

  Finder washed(Key key) =>
      find.descendant(of: find.byKey(key), matching: find.byType(CoverWash));

  Future<void> finish(WidgetTester tester, Key key) async {
    for (var i = 0; i < 100; i++) {
      await tester.runAsync(
        () => Future<void>.delayed(const Duration(milliseconds: 20)),
      );
      await tester.pump();
      if (drawn(tester, key) != null && washed(key).evaluate().isNotEmpty) {
        return;
      }
    }
    fail('the light never came');
  }

  testWidgets('the page has the raised player\'s light in its first frame', (
    tester,
  ) async {
    final source = (await tester.runAsync(cover))!;
    await show(tester, [light(source, first)]);
    expect(drawn(tester, first), isNull);
    await finish(tester, first);

    await show(tester, [light(source, first), light(source, second)]);
    expect(drawn(tester, second)!.isCloneOf(drawn(tester, first)!), isTrue);
    expect(washed(second), findsOneWidget);

    await show(tester, [light(source, second)]);
    expect(drawn(tester, second)!.debugDisposed, isFalse);
  });

  testWidgets('another book never borrows the light', (tester) async {
    final source = (await tester.runAsync(cover))!;
    await show(tester, [light(source, first)]);
    await finish(tester, first);
    await show(tester, [
      light(source, first),
      light(source, second, subject: 'another'),
    ]);
    expect(drawn(tester, second), isNull);
  });

  testWidgets('a light drawn again from the same cover is left as it is', (
    tester,
  ) async {
    final source = (await tester.runAsync(cover))!;
    await show(tester, [light(source, first)]);
    for (var i = 0; i < 6; i++) {
      await tester.runAsync(
        () => Future<void>.delayed(const Duration(milliseconds: 40)),
      );
      await show(tester, [light(source, first)]);
    }
    final before = drawn(tester, first);
    expect(before, isNotNull);
    await show(tester, [light(source, first)]);
    await tester.runAsync(
      () => Future<void>.delayed(const Duration(milliseconds: 200)),
    );
    await tester.pump();
    expect(drawn(tester, first), same(before));
  });
}
