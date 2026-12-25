import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

import '../cover_colors.dart';
import 'glow.dart' show GlowSource;

abstract final class GlowPicture {
  static const size = Size(960, 540);
  static const pane = Color(0xff2b2f33);
  static const _small = Size(112, 63);

  static Color ground(CoverColors colors) => colors.primary
      .withLightness(.095)
      .withSaturation(colors.primary.saturation * .62)
      .toColor();

  static Color warmth(CoverColors colors) => colors.accent
      .withLightness(.52)
      .withSaturation((colors.accent.saturation * .9).clamp(0, 1))
      .toColor();

  static Future<ui.Image> draw(GlowSource source) async {
    final soft = switch (source.cover) {
      final cover? => await _softened(cover),
      _ => null,
    };
    final recorder = ui.PictureRecorder();
    _paint(Canvas(recorder), source.colors, soft);
    final bright = recorder.endRecording();
    final calmed = ui.PictureRecorder();
    final share = await _calm(bright);
    Canvas(calmed)
      ..saveLayer(
        Offset.zero & size,
        Paint()
          ..colorFilter = ColorFilter.matrix([
            ...[share, 0, 0, 0, 0],
            ...[0, share, 0, 0, 0],
            ...[0, 0, share, 0, 0],
            ...[0, 0, 0, 1, 0],
          ]),
      )
      ..drawPicture(bright)
      ..restore();
    final picture = calmed.endRecording();
    try {
      return await picture.toImage(size.width.ceil(), size.height.ceil());
    } finally {
      picture.dispose();
      bright.dispose();
      soft?.dispose();
    }
  }

  static const _lightest = .115, _words = .86;

  static Future<double> _calm(ui.Picture bright) async {
    const wide = 96, tall = 54;
    final recorder = ui.PictureRecorder();
    Canvas(recorder)
      ..scale(wide / size.width, tall / size.height)
      ..drawPicture(bright);
    final small = recorder.endRecording();
    final image = await small.toImage(wide, tall);
    small.dispose();
    final data = await image.toByteData();
    image.dispose();
    if (data == null) return 1;
    var most = 0.0;
    for (var y = 0; y < tall; y++) {
      for (var x = 0; x < wide * _words; x++) {
        final at = (y * wide + x) * 4;
        final light = Color.fromARGB(
          255,
          data.getUint8(at),
          data.getUint8(at + 1),
          data.getUint8(at + 2),
        ).computeLuminance();
        if (light > most) most = light;
      }
    }
    return most <= _lightest
        ? 1
        : math.pow(_lightest / most, 1 / 2.2).toDouble();
  }

  static Future<ui.Image> _softened(ui.Image cover) async {
    final recorder = ui.PictureRecorder();
    final canvas = Canvas(recorder);
    final frame = Offset.zero & _small;
    canvas
      ..saveLayer(
        frame,
        Paint()
          ..imageFilter = ui.ImageFilter.blur(
            sigmaX: 13,
            sigmaY: 9,
            tileMode: TileMode.clamp,
          ),
      )
      ..drawImageRect(
        cover,
        Rect.fromLTWH(0, 0, cover.width.toDouble(), cover.height.toDouble()),
        frame,
        Paint()..filterQuality = FilterQuality.medium,
      )
      ..restore();
    final picture = recorder.endRecording();
    try {
      return await picture.toImage(_small.width.ceil(), _small.height.ceil());
    } finally {
      picture.dispose();
    }
  }

  static const _vivid = ColorFilter.matrix([
    ...[2.02, -.54, -.05, 0, 2],
    ...[-.17, 1.69, -.05, 0, 2],
    ...[-.17, -.54, 2.18, 0, 2],
    ...[0, 0, 0, 1, 0],
  ]);

  static void _paint(Canvas canvas, CoverColors colors, ui.Image? soft) {
    final frame = Offset.zero & size;
    final deep = ground(colors);
    final base = colors.primary, accent = colors.accent;
    Color tint(HSLColor color, double light, double strength) => color
        .withLightness(light)
        .withSaturation((color.saturation * strength).clamp(0, 1))
        .toColor();
    void fall(List<Color> colors, List<double> stops, {bool along = false}) =>
        canvas.drawRect(
          frame,
          Paint()
            ..shader = LinearGradient(
              begin: along ? Alignment.centerLeft : Alignment.topCenter,
              end: along ? Alignment.centerRight : Alignment.bottomCenter,
              colors: colors,
              stops: stops,
            ).createShader(frame),
        );
    void pool(Offset at, Size reach, Color color, double strength) {
      canvas
        ..save()
        ..translate(at.dx * size.width, at.dy * size.height)
        ..scale(reach.width * size.width, reach.height * size.height)
        ..drawRect(
          const Rect.fromLTRB(-8, -8, 8, 8),
          Paint()
            ..shader = ui.Gradient.radial(
              Offset.zero,
              1,
              [
                for (final share in const [1.0, .73, .32, .08, 0.0])
                  color.withValues(alpha: strength * share),
              ],
              const [0, .38, .66, .86, 1],
            ),
        )
        ..restore();
    }

    canvas
      ..clipRect(frame)
      ..drawColor(deep, BlendMode.src);
    if (soft != null) {
      canvas.drawImageRect(
        soft,
        Offset.zero & _small,
        Rect.fromCenter(
          center: Offset(size.width * .5, size.height * .38),
          width: size.width * 1.12,
          height: size.height * 1.2,
        ),
        Paint()
          ..filterQuality = FilterQuality.medium
          ..colorFilter = _vivid,
      );
    }
    fall(
      [
        tint(base, .25, .78).withValues(alpha: .82),
        tint(base, .19, .86).withValues(alpha: .62),
        tint(base, .12, .61).withValues(alpha: .89),
      ],
      const [0, .46, 1],
    );
    pool(const Offset(.30, .02), const Size(.72, .92), tint(base, .42, .9), .8);
    pool(
      const Offset(.99, .30),
      const Size(.46, .82),
      tint(accent, .47, .91),
      .92,
    );
    pool(const Offset(.70, .06), const Size(.4, .7), tint(base, .34, .85), .6);
    fall(
      [
        Colors.black.withValues(alpha: .14),
        Colors.transparent,
        deep.withValues(alpha: .34),
        deep.withValues(alpha: .86),
        deep,
      ],
      const [0, .2, .5, .78, .97],
    );
  }
}
