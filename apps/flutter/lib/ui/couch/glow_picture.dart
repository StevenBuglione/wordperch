import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

import '../cover_colors.dart';
import 'glow.dart' show GlowSource;

abstract final class GlowPicture {
  static const size = Size(960, 540);
  static const pane = Color(0xff2b2f33);
  static const _small = Size(112, 63);

  static Future<ui.Image> draw(GlowSource source) async {
    final soft = switch (source.cover) {
      final cover? => await _softened(cover),
      _ => null,
    };
    final deep = _deep(source.colors);
    final bright = _record((canvas) => _paint(canvas, source.colors, soft));
    final (left, right) = await _lightest(bright);
    final share = _share(right, _show), veil = 1 - _share(left * share, _read);
    final green = _gold(source.colors.primary) || _gold(source.colors.accent)
        ? math.pow(share, 1.7).toDouble()
        : share;
    final picture = _record((canvas) {
      canvas
        ..saveLayer(
          frame,
          Paint()
            ..colorFilter = ColorFilter.matrix([
              ...[share, 0, 0, 0, 0],
              ...[0, green, 0, 0, 0],
              ...[0, 0, share, 0, 0],
              ...[0, 0, 0, 1, 0],
            ]),
        )
        ..drawPicture(bright)
        ..restore();
      _fall(
        canvas,
        [
          deep.withValues(alpha: veil),
          deep.withValues(alpha: veil),
          deep.withValues(alpha: 0),
        ],
        const [0, .5, .74],
        along: true,
      );
    });
    try {
      return await picture.toImage(size.width.ceil(), size.height.ceil());
    } finally {
      picture.dispose();
      bright.dispose();
      soft?.dispose();
    }
  }

  static const _show = .34, _read = .1;
  static final frame = Offset.zero & size;

  static ui.Picture _record(void Function(Canvas canvas) paint) {
    final recorder = ui.PictureRecorder();
    paint(Canvas(recorder));
    return recorder.endRecording();
  }

  static bool _gold(HSLColor color) =>
      color.hue > 40 && color.hue < 72 && color.saturation > .4;

  static double _share(double light, double most) =>
      light <= most ? 1 : math.pow(most / light, 1 / 2.2).toDouble();

  static Color _deep(CoverColors colors) => colors.primary
      .withLightness(.045)
      .withSaturation(math.min(colors.primary.saturation, .55))
      .toColor();

  static Future<(double, double)> _lightest(ui.Picture bright) async {
    const wide = 96, tall = 54;
    final small = _record(
      (canvas) => canvas
        ..scale(wide / size.width, tall / size.height)
        ..drawPicture(bright),
    );
    final image = await small.toImage(wide, tall);
    small.dispose();
    final data = await image.toByteData();
    image.dispose();
    if (data == null) return (0.0, 0.0);
    var left = 0.0, right = 0.0;
    for (var y = 0; y < tall; y++) {
      for (var x = 0; x < wide; x++) {
        final at = (y * wide + x) * 4;
        final light = Color.fromARGB(
          255,
          data.getUint8(at),
          data.getUint8(at + 1),
          data.getUint8(at + 2),
        ).computeLuminance();
        if (x < wide * .52) left = math.max(left, light);
        right = math.max(right, light);
      }
    }
    return (left, right);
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

  static void _fall(
    Canvas canvas,
    List<Color> colors,
    List<double> stops, {
    bool along = false,
  }) => canvas.drawRect(
    frame,
    Paint()
      ..shader = LinearGradient(
        begin: along ? Alignment.centerLeft : Alignment.topCenter,
        end: along ? Alignment.centerRight : Alignment.bottomCenter,
        colors: colors,
        stops: stops,
      ).createShader(frame),
  );

  static void _paint(Canvas canvas, CoverColors colors, ui.Image? soft) {
    final deep = _deep(colors);
    final base = colors.primary, accent = colors.accent;
    Color tint(HSLColor color, double light) =>
        color.withLightness(light).toColor();
    canvas
      ..clipRect(frame)
      ..drawColor(tint(base, .24), BlendMode.src);
    if (soft != null) {
      canvas.drawImageRect(
        soft,
        frameOf(soft),
        Rect.fromCenter(
          center: frame.center,
          width: size.width * 1.1,
          height: size.height * 1.16,
        ),
        Paint()
          ..filterQuality = FilterQuality.medium
          ..colorFilter = _vivid,
      );
    } else {
      canvas.drawRect(
        frame,
        Paint()
          ..shader = ui.Gradient.radial(
            Offset(size.width * .78, size.height * .3),
            size.width * .62,
            [tint(accent, .42), tint(base, .32), tint(base, .16)],
            const [0, .5, 1],
          ),
      );
    }
    _fall(
      canvas,
      [
        deep.withValues(alpha: .8),
        deep.withValues(alpha: .44),
        deep.withValues(alpha: 0),
      ],
      const [0, .42, .7],
      along: true,
    );
    _fall(
      canvas,
      [
        deep.withValues(alpha: 0),
        deep.withValues(alpha: .35),
        deep.withValues(alpha: .93),
      ],
      const [.54, .76, 1],
    );
  }

  static Rect frameOf(ui.Image image) =>
      Offset.zero & Size(image.width.toDouble(), image.height.toDouble());
}
