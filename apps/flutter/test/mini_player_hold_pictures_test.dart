@Tags(['impeller'])
library;

import 'dart:io';
import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/reader/held_bar.dart';
import 'package:wordperch_playground/reader/mini_player.dart';
import 'package:wordperch_playground/ui/glass_layer.dart';

import 'support/evening.dart';
import 'support/kept_book.dart';
import 'support/phone_tour.dart';

final _pictures = Platform.environment['HOLD_PICTURES'];

Future<void> _save(WidgetTester tester, String name) async {
  final folder = _pictures;
  if (folder == null) return;
  final view = tester.binding.renderViews.first;
  final layer = view.debugLayer! as OffsetLayer;
  await tester.runAsync(() async {
    final picture = await layer.toImage(Offset.zero & tester.view.physicalSize);
    final data = await picture.toByteData(format: ui.ImageByteFormat.png);
    File('$folder/$name.png')
      ..parent.createSync(recursive: true)
      ..writeAsBytesSync(data!.buffer.asUint8List());
    picture.dispose();
  });
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  Future<void> hold(PhoneTour tour, String name) async {
    final tester = tour.tester;
    await tester.runAsync(() async {
      GlassBend.ready.value ??= await ui.FragmentProgram.fromAsset(
        'shaders/glass.frag',
      );
    });
    const edges = FakeViewPadding(top: 118, bottom: 68);
    tester.view
      ..devicePixelRatio = 2
      ..physicalSize = const Size(804, 1748)
      ..padding = edges
      ..viewPadding = edges;
    debugDisableShadows = false;
    void again(RenderObject object) {
      object
        ..markNeedsPaint()
        ..visitChildren(again);
    }

    again(tester.binding.renderViews.first);
    await tour.settle(3);
    final bar = tester.getRect(find.byType(HeldBar).hitTestable().first);
    final finger = await tester.startGesture(bar.center.translate(-20, 2));
    var at = 0;
    Future<void> film(int until) async {
      while (at < until) {
        await tester.pump(const Duration(microseconds: 16667));
        at++;
        await _save(tester, '$name/${'$at'.padLeft(3, '0')}');
      }
    }

    await film(75);
    final top = find.text('Contents').hitTestable();
    await finger.moveTo(tester.getCenter(top));
    await film(85);
    await finger.moveTo(tester.getCenter(find.text('Listen').hitTestable()));
    await film(95);
    final head = tester.getCenter(find.text('Listen').hitTestable()).dy - 50;
    for (var i = 0; i < 30; i++) {
      await finger.moveTo(Offset(bar.center.dx, head - i * 5));
      await film(at + 1);
    }
    await finger.up();
    await film(at + 45);
    debugDisableShadows = true;
    again(tester.binding.renderViews.first);
    await tour.settle(1);
  }

  for (final (tone, appearance) in const [
    ('dark', 'DARK'),
    ('light', 'PAPER'),
  ]) {
    testWidgets('the bar opens into a card, $tone', (tester) async {
      await evening(tester, appearance: appearance, (evening) async {
        final tour = evening.tour;
        await tester.binding.handlePopRoute();
        await tour.settle(20);
        await tour.tap('Resume');
        await tour.settle(30);
        await tester.binding.handlePopRoute();
        await tour.settle(30);
        await tour.loadPictures();
        await hold(tour, 'read-$tone');
      });
    }, timeout: const Timeout(Duration(minutes: 5)));

    testWidgets('the bar opens into a card while listening, $tone', (
      tester,
    ) async {
      await evening(tester, appearance: appearance, (evening) async {
        await keepListening(evening.tour);
        await evening.tour.loadPictures();
        expect(find.byType(MiniPlayer).hitTestable(), findsOneWidget);
        await hold(evening.tour, 'listen-$tone');
      });
    }, timeout: const Timeout(Duration(minutes: 5)));
  }
}
