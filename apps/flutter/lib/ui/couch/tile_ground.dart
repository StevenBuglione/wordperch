import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

import 'glow_picture.dart';

class TileGround {
  const TileGround(this.image, this.levels);
  final ui.Image image;
  final TileLevels levels;

  static const size = Size(48, 64);

  static Future<TileGround> draw(ui.Image cover) async {
    final image = await GlowPicture.softened(cover, size, 11, 6);
    final data = await image.toByteData();
    if (data == null) return TileGround(image, TileLevels.safest);
    var sum = 0.0, most = 0.0;
    final wide = image.width, tall = image.height;
    for (var y = 0; y < tall; y++) {
      for (var x = 0; x < wide; x++) {
        final at = (y * wide + x) * 4;
        final light = Color.fromARGB(
          255,
          data.getUint8(at),
          data.getUint8(at + 1),
          data.getUint8(at + 2),
        ).computeLuminance();
        sum += light;
        if (y > tall * TileLevels.words) most = math.max(most, light);
      }
    }
    return TileGround(image, TileLevels.of(sum / (wide * tall), most));
  }
}

class TileLevels {
  const TileLevels(this.over, this.foot);
  factory TileLevels.of(double mean, double most) {
    final over = _veil(mean, _brightest);
    return TileLevels(over, math.max(over + .16, _veil(most, _underWords)));
  }
  factory TileLevels.cloth(Color color) {
    final light = color.computeLuminance();
    return TileLevels.of(light, light);
  }
  final double over, foot;

  static const safest = TileLevels(.4, .7);
  static const words = .62;
  static const _brightest = .3, _underWords = .11;

  static double _veil(double light, double most) =>
      light <= most ? 0 : 1 - math.pow(most / light, 1 / 2.2).toDouble();
}

class TileFace extends StatelessWidget {
  const TileFace({
    required this.cloth,
    this.ground,
    this.worded = false,
    super.key,
  });
  final Color cloth;
  final TileGround? ground;
  final bool worded;

  @override
  Widget build(BuildContext context) {
    final levels = ground?.levels ?? TileLevels.cloth(cloth);
    return DecoratedBox(
      position: DecorationPosition.foreground,
      decoration: BoxDecoration(
        gradient: LinearGradient(
          begin: Alignment.topCenter,
          end: Alignment.bottomCenter,
          stops: const [0, .42, .72, 1],
          colors: [
            for (final share in [
              levels.over,
              levels.over,
              if (worded) ...[
                levels.foot,
                math.min(1.0, levels.foot + .06),
              ] else ...[
                levels.over,
                math.min(1.0, levels.over + .14),
              ],
            ])
              Colors.black.withValues(alpha: share),
          ],
        ),
      ),
      child: switch (ground) {
        final drawn? => RawImage(image: drawn.image, fit: BoxFit.fill),
        _ => DecoratedBox(
          decoration: BoxDecoration(
            gradient: LinearGradient(
              begin: const Alignment(-.5, -1),
              end: const Alignment(.5, 1),
              stops: const [0, .6],
              colors: [Color.alphaBlend(const Color(0x42ffffff), cloth), cloth],
            ),
          ),
        ),
      },
    );
  }
}
