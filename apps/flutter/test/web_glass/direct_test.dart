import 'dart:io';
import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/experiments/web_glass/page.dart';
import 'package:wordperch_playground/ui/backdrop_strip.dart';
import 'package:wordperch_playground/ui/glass_layer.dart';

void main() {
  final out = Platform.environment['WEB_GLASS_SHOTS'];
  for (final route in [GlassRoute.app, GlassRoute.capture]) {
    for (final (pale, fade) in [
      (false, false),
      (true, false),
      (false, true),
      (true, true),
    ]) {
      testWidgets('${route.name} pale $pale fade $fade', (tester) async {
        tester.view
          ..physicalSize = const Size(1206, 2622)
          ..devicePixelRatio = 3
          ..padding = FakeViewPadding(top: fade ? 186 : 0);
        addTearDown(tester.view.reset);
        StripLayer.used = route == GlassRoute.capture;
        addTearDown(() => StripLayer.used = false);
        final covers = (await tester.runAsync(() async {
          final font = FontLoader('Inter')
            ..addFont(rootBundle.load('assets/inter.ttf'));
          await font.load();
          GlassBend.ready.value ??= await ui.FragmentProgram.fromAsset(
            'shaders/glass.frag',
          );
          return paintCovers(24);
        }))!;
        final key = GlobalKey();
        await tester.pumpWidget(
          RepaintBoundary(
            key: key,
            child: Directionality(
              textDirection: TextDirection.ltr,
              child: MediaQuery.fromView(
                view: tester.view,
                child: WebGlassPage(
                  covers: covers,
                  route: route,
                  pale: pale,
                  menu: !fade,
                  fade: fade,
                ),
              ),
            ),
          ),
        );
        for (var i = 0; i < (fade ? 4 : 1); i++) {
          await tester.runAsync(
            () => Future<void>.delayed(const Duration(milliseconds: 60)),
          );
          await tester.pump(const Duration(milliseconds: 400));
        }
        final bytes = await tester.runAsync(() async {
          final box =
              key.currentContext!.findRenderObject()! as RenderRepaintBoundary;
          final image = await box.toImage(pixelRatio: 3);
          return image.toByteData(format: ui.ImageByteFormat.png);
        });
        if (out != null) {
          File(
            '$out/linux-${route.name}-${fade ? 'fade-' : ''}${pale ? 'day' : 'night'}.png',
          ).writeAsBytesSync(bytes!.buffer.asUint8List());
        }
      }, skip: !ui.ImageFilter.isShaderFilterSupported);
    }
  }
}
