import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';

import '../domain/glass_tone.dart';

abstract final class GlassShadow {
  static const _blur = 13.0, most = 32;
  static const _reach = GlassForm.shadeOutside * 1.6 + GlassForm.shadeDrop;
  static final _kept = <(double, double, double, double), ui.Image>{};
  static int get kept => _kept.length;
  static int drawn = 0;
  static Size get last => switch (_kept.keys.last) {
    (final width, final height, _, _) => Size(width, height),
  };

  static double _near(double length, double step) {
    final whole = length.roundToDouble();
    return (length - whole).abs() < .05
        ? whole
        : math.max(step, (length / step).roundToDouble() * step);
  }

  static (Size, double) exact(Size size, double radius) {
    final corner = _corners(radius);
    return (
      Size(math.min(size.width, corner), math.min(size.height, corner)),
      radius,
    );
  }

  static double _corners(double radius) =>
      (radius * 1.5 + _blur * 3).ceilToDouble() * 2 + 2;

  static bool even(Size size, double radius) =>
      _whole(size.width) &&
      _whole(size.height) &&
      (_whole(radius) || (size.shortestSide - radius * 2).abs() < .05);

  static bool _whole(double length) =>
      (length - length.roundToDouble()).abs() < .05;

  static (Size, double) shared(Size size, double radius) {
    final height = _near(size.height, 4);
    final still = _near(size.width, 8);
    final width = (size.width - size.height).abs() < 4 && still != size.width
        ? height
        : still;
    final short = math.min(size.width, size.height);
    final round = short - radius * 2 < 1
        ? math.min(width, height) / 2
        : _near(radius, 2);
    final corner = _corners(round);
    return (Size(math.min(width, corner), math.min(height, corner)), round);
  }

  static void paint(
    Canvas canvas,
    Rect box,
    double radius,
    double strength, {
    bool moving = false,
  }) {
    if (box.isEmpty || strength <= 0) return;
    final view = RendererBinding.instance.platformDispatcher.implicitView;
    final ratio = view?.devicePixelRatio ?? 3;
    final settled = !moving && !even(box.size, radius);
    final (small, round) = settled
        ? exact(box.size, radius)
        : shared(box.size, radius);
    final key = (small.width, small.height, round, ratio);
    final image = _kept.remove(key) ?? _draw(small, round, ratio);
    _kept[key] = image;
    if (_kept.length > most) _kept.remove(_kept.keys.first)!.dispose();
    final whole = box.inflate(_reach);
    canvas
      ..save()
      ..translate(whole.left, whole.top)
      ..scale(1 / ratio)
      ..drawImageNine(
        image,
        Rect.fromCenter(
          center: Offset(image.width / 2, image.height / 2),
          width: ratio,
          height: ratio,
        ),
        Offset.zero & whole.size * ratio,
        Paint()
          ..color = Color.fromRGBO(0, 0, 0, strength)
          ..filterQuality = FilterQuality.low,
      )
      ..restore();
  }

  static ui.Image _draw(Size size, double radius, double ratio) {
    drawn++;
    final edge = RSuperellipse.fromRectAndRadius(
      const Offset(_reach, _reach) & size,
      Radius.circular(radius),
    );
    final recorder = ui.PictureRecorder();
    ui.Canvas(recorder)
      ..scale(ratio)
      ..clipPath(
        Path()
          ..fillType = PathFillType.evenOdd
          ..addRect(edge.outerRect.inflate(_reach))
          ..addRSuperellipse(edge),
      )
      ..drawRSuperellipse(
        edge.shift(const Offset(0, GlassForm.shadeDrop)),
        Paint()..maskFilter = const MaskFilter.blur(BlurStyle.normal, _blur),
      );
    final picture = recorder.endRecording();
    try {
      return picture.toImageSync(
        ((size.width + _reach * 2) * ratio).ceil(),
        ((size.height + _reach * 2) * ratio).ceil(),
      );
    } finally {
      picture.dispose();
    }
  }
}
