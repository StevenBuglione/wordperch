import 'dart:async';
import 'dart:ui' as ui;

import 'package:flutter/widgets.dart';

import '../cover_colors.dart';

class CoverAura {
  const CoverAura(this.picture, this.hue);
  final ui.Image picture;
  final HSLColor hue;

  static const plain = HSLColor.fromAHSL(1, 30, 0, .5);

  static Color ground(HSLColor hue, {required bool dark}) => dark
      ? hue
            .withSaturation((hue.saturation * .5).clamp(0, .42))
            .withLightness(.075)
            .toColor()
      : hue
            .withSaturation((hue.saturation * .6).clamp(0, .5))
            .withLightness(.93)
            .toColor();

  static Future<CoverAura?> of(ImageProvider cover) async {
    final found = Completer<ImageInfo?>();
    final stream = ResizeImage(
      cover,
      width: 240,
      policy: ResizeImagePolicy.fit,
    ).resolve(ImageConfiguration.empty);
    final listener = ImageStreamListener((info, _) {
      if (found.isCompleted) return info.dispose();
      found.complete(info);
    }, onError: (_, _) => found.isCompleted ? null : found.complete(null));
    stream.addListener(listener);
    final info = await found.future;
    stream.removeListener(listener);
    if (info == null) return null;
    final colors = await CoverColors.resolve(cover, info.image);
    final picture = await _soft(info.image);
    info.dispose();
    return CoverAura(picture, colors?.primary ?? plain);
  }

  static Future<CoverAura> cloth(Color ground, Color foil) async {
    const whole = Rect.fromLTWH(0, 0, 96, 144);
    final recorder = ui.PictureRecorder();
    Canvas(recorder).drawRect(
      whole,
      Paint()
        ..shader = ui.Gradient.linear(
          whole.topLeft,
          whole.bottomRight,
          [Color.lerp(ground, foil, .5)!, ground, ground],
          const [0, .5, 1],
        ),
    );
    final cloth = await recorder.endRecording().toImage(96, 144);
    final picture = await _soft(cloth);
    cloth.dispose();
    return CoverAura(picture, HSLColor.fromColor(ground));
  }

  static Future<ui.Image> _soft(ui.Image cover) async {
    var small = cover;
    var from = Rect.fromLTWH(0, 0, cover.width.toDouble(), cover.height * .72);
    for (final side in const [96.0, 24.0, 6.0]) {
      final recorder = ui.PictureRecorder();
      final whole = Rect.fromLTWH(0, 0, side, side);
      Canvas(recorder).drawImageRect(
        small,
        from,
        whole,
        Paint()..filterQuality = FilterQuality.medium,
      );
      final next = await recorder.endRecording().toImage(
        side.toInt(),
        side.toInt(),
      );
      if (small != cover) small.dispose();
      small = next;
      from = whole;
    }
    const whole = Rect.fromLTWH(0, 0, 128, 128);
    final recorder = ui.PictureRecorder();
    Canvas(recorder)
      ..saveLayer(whole, Paint())
      ..drawImageRect(
        small,
        from,
        whole,
        Paint()..filterQuality = FilterQuality.high,
      )
      ..drawRect(
        whole,
        Paint()
          ..blendMode = BlendMode.dstIn
          ..shader = ui.Gradient.radial(
            whole.center,
            64,
            const [Color(0xffffffff), Color(0xb3ffffff), Color(0x00ffffff)],
            const [0, .45, 1],
          ),
      )
      ..restore();
    final soft = await recorder.endRecording().toImage(128, 128);
    small.dispose();
    return soft;
  }

  void dispose() => picture.dispose();
}
