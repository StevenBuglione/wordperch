@Tags(['impeller'])
library;

import 'dart:io';
import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/ui/backdrop_strip.dart';
import 'package:wordperch_playground/ui/glass_layer.dart';
import 'package:wordperch_playground/ui/glass_look.dart';
import 'package:wordperch_playground/ui/glass_pane.dart';

class _Stripes extends CustomPainter {
  const _Stripes();

  @override
  void paint(Canvas canvas, Size size) {
    for (var i = 0; i < 30; i++) {
      canvas.drawRect(
        Rect.fromLTWH(0, i * 10.0, size.width, 10),
        Paint()..color = HSLColor.fromAHSL(1, i * 47 % 360, .8, .5).toColor(),
      );
    }
  }

  @override
  bool shouldRepaint(_Stripes old) => false;
}

class _Page extends CustomClipper<RRect> {
  const _Page(this.radius, this.short);
  final double radius, short;

  @override
  RRect getClip(Size size) => RRect.fromLTRBR(
    0,
    0,
    size.width - short,
    size.height - short,
    Radius.circular(radius),
  );

  @override
  bool shouldReclip(_Page old) => old.radius != radius || old.short != short;
}

void main() {
  const page = Positioned.fill(
    child: RepaintBoundary(child: CustomPaint(painter: _Stripes())),
  );
  final glass = Positioned.fill(
    child: GlassPane(
      look: GlassLook.night,
      shapes: (size) => [
        GlassShape(Rect.fromLTWH(4, size.height - 74, size.width - 8, 70), 30),
      ],
      child: const SizedBox.expand(),
    ),
  );
  final both = Stack(children: [page, glass]);
  final cases = <String, Widget>{
    'a rounded clip': ClipRRect(
      borderRadius: BorderRadius.circular(36),
      child: both,
    ),
    'a superellipse clip': ClipRSuperellipse(
      borderRadius: BorderRadius.circular(36),
      child: both,
    ),
    'an oval clip': ClipOval(child: both),
    'a fading page': Opacity(opacity: .5, child: both),
    'a fading page in a rounded clip': ClipRRect(
      borderRadius: BorderRadius.circular(36),
      child: Opacity(opacity: .5, child: both),
    ),
    'a moved and scaled page': Transform.translate(
      offset: const Offset(9, 5),
      child: Transform.scale(scale: .8, child: both),
    ),
  };
  final out = Platform.environment['WEB_GLASS_SHOTS'];

  Widget clipped(
    double radius,
    Rect Function(Size size) box, {
    double short = 0,
  }) => Directionality(
    textDirection: TextDirection.ltr,
    child: ClipRRect(
      clipper: _Page(radius, short),
      child: Stack(
        children: [
          page,
          Positioned.fill(
            child: GlassPane(
              look: GlassLook.night,
              shapes: (size) => [GlassShape(box(size), 24)],
              child: const SizedBox.expand(),
            ),
          ),
        ],
      ),
    ),
  );
  Rect corner(Size size) =>
      Rect.fromLTWH(size.width - 50, size.height - 50, 48, 48);
  final whole = <String, (Widget, bool)>{
    'in the middle of a rounded page': (
      clipped(
        36,
        (size) => Rect.fromCircle(center: size.center(Offset.zero), radius: 24),
      ),
      false,
    ),
    'at the edge of a square page': (clipped(0, corner), false),
    'at the edge of a page that is almost open': (
      clipped(0, corner, short: .003),
      true,
    ),
  };

  for (final MapEntry(key: place, value: (scene, cut)) in whole.entries) {
    testWidgets('glass $place is ${cut ? 'cut' : 'drawn straight'}', (
      tester,
    ) async {
      tester.view
        ..physicalSize = const Size(600, 600)
        ..devicePixelRatio = 2;
      addTearDown(tester.view.reset);
      StripLayer.used = true;
      addTearDown(() => StripLayer.used = false);
      await tester.runAsync(() async {
        GlassBend.ready.value ??= await ui.FragmentProgram.fromAsset(
          'shaders/glass.frag',
        );
      });
      final flat = StripLayer.flat, taken = StripLayer.taken;
      await tester.pumpWidget(scene);
      expect(StripLayer.taken, greaterThan(taken));
      expect(StripLayer.flat > flat, cut);
    });
  }

  for (final MapEntry(key: name, value: scene) in cases.entries) {
    testWidgets('$name shows the same glass through a strip', (tester) async {
      tester.view
        ..physicalSize = const Size(600, 600)
        ..devicePixelRatio = 2;
      addTearDown(tester.view.reset);
      addTearDown(() => StripLayer.used = false);
      await tester.runAsync(() async {
        GlassBend.ready.value ??= await ui.FragmentProgram.fromAsset(
          'shaders/glass.frag',
        );
      });
      Future<List<int>> shot({required bool strip}) async {
        StripLayer.used = strip;
        final key = GlobalKey();
        await tester.pumpWidget(
          RepaintBoundary(
            key: key,
            child: Directionality(
              textDirection: TextDirection.ltr,
              child: ColoredBox(color: const Color(0xff202020), child: scene),
            ),
          ),
        );
        await tester.pump();
        return (await tester.runAsync(() async {
          final box =
              key.currentContext!.findRenderObject()! as RenderRepaintBoundary;
          final image = await box.toImage(pixelRatio: 2);
          if (out != null) {
            final file = '$out/nested-${name.replaceAll(' ', '-')}-$strip.png';
            final png = await image.toByteData(format: ui.ImageByteFormat.png);
            File(file).writeAsBytesSync(png!.buffer.asUint8List());
          }
          return (await image.toByteData())!.buffer.asUint8List();
        }))!;
      }

      final direct = await shot(strip: false);
      await tester.pumpWidget(const SizedBox());
      final flat = StripLayer.flat;
      final strip = await shot(strip: true);
      expect(StripLayer.flat > flat, name.contains(RegExp('clip|oval')));
      var most = 0, over = 0;
      for (var i = 0; i < direct.length; i++) {
        final apart = (direct[i] - strip[i]).abs();
        most = math.max(most, apart);
        if (apart > 8) over++;
      }
      debugPrint('NESTED $name: most $most, over 8: $over');
      expect(over, lessThan(6000));
    });
  }
}
