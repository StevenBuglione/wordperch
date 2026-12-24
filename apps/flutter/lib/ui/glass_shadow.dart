import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';

import '../domain/glass_tone.dart';

abstract final class GlassShadow {
  static const _blur = 13.0, most = 16;
  static const _reach = GlassForm.shadeOutside * 1.6 + GlassForm.shadeDrop;
  static final _kept = <(double, double, double, double), ui.Image>{};
  static int get kept => _kept.length;

  static void paint(Canvas canvas, Rect box, double radius, double strength) {
    if (box.isEmpty || strength <= 0) return;
    final view = RendererBinding.instance.platformDispatcher.implicitView;
    final ratio = view?.devicePixelRatio ?? 3;
    final corner = (radius * 1.5 + _blur * 3).ceilToDouble();
    final small = Size(
      math.min(box.width, corner * 2 + 2),
      math.min(box.height, corner * 2 + 2),
    );
    final key = (small.width, small.height, radius, ratio);
    final image = _kept.remove(key) ?? _draw(small, radius, ratio);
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
