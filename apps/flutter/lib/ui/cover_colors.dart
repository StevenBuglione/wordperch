import 'dart:math' as math;
import 'dart:typed_data';
import 'dart:ui' as ui;
import 'package:material_ui/material_ui.dart';

class CoverColors {
  const CoverColors(this.primary, this.accent);

  final HSLColor primary, accent;

  static final _cache = Expando<Future<CoverColors?>>();

  static Future<CoverColors?> resolve(Object edition, ui.Image source) =>
      _cache[edition] ??= _sample(source);

  static Future<CoverColors?> _sample(ui.Image source) async {
    const width = 24, height = 32;
    final recorder = ui.PictureRecorder();
    final canvas = Canvas(recorder);
    canvas.drawImageRect(
      source,
      Rect.fromLTWH(0, 0, source.width.toDouble(), source.height.toDouble()),
      const Rect.fromLTWH(0, 0, 24, 32),
      Paint()..filterQuality = FilterQuality.medium,
    );
    final picture = recorder.endRecording();
    ui.Image? thumbnail;
    try {
      thumbnail = await picture.toImage(width, height);
      final pixels = await thumbnail.toByteData(
        format: ui.ImageByteFormat.rawStraightRgba,
      );
      return pixels == null ? null : CoverColors.fromPixels(pixels);
    } on Exception {
      return null;
    } finally {
      thumbnail?.dispose();
      picture.dispose();
    }
  }

  factory CoverColors.fromPixels(ByteData rgba) {
    final bins = List.generate(24, (i) => _Swatch(i * 15.0));
    var pixels = 0;
    var chroma = 0.0;
    for (var i = 0; i + 3 < rgba.lengthInBytes; i += 4) {
      final color = Color.fromARGB(
        rgba.getUint8(i + 3),
        rgba.getUint8(i),
        rgba.getUint8(i + 1),
        rgba.getUint8(i + 2),
      );
      if (color.a < .5) continue;
      pixels++;
      final span =
          math.max(color.r, math.max(color.g, color.b)) -
          math.min(color.r, math.min(color.g, color.b));
      if (span < .05) continue;
      chroma += span;
      final hsl = HSLColor.fromColor(color);
      final index = (hsl.hue / 15).round();
      for (var j = index - 1; j <= index + 1; j++) {
        bins[j % bins.length].add(hsl, math.sqrt(span) * (j == index ? 1 : .4));
      }
    }
    bins.sort((a, b) => b.weight.compareTo(a.weight));
    final main = bins.first;
    final second = bins.firstWhere((s) {
      final angle = (s.center - main.center).abs();
      return math.min(angle, 360 - angle) >= 45 &&
          s.weight >= main.weight * .075;
    }, orElse: () => main);
    final strength = (chroma / math.max(pixels, 1) * 6).clamp(0.0, 1.0);
    final anchor =
        second.weight >= main.weight * .45 && second.light < main.light - .04
        ? second
        : main;
    final highlight = anchor == main ? second : main;
    return CoverColors(anchor.tone(strength), highlight.tone(strength));
  }
}

class _Swatch {
  _Swatch(this.center);
  final double center;
  double weight = 0, hueOffset = 0, saturation = 0, brightness = 0;
  double get light => weight == 0 ? 0 : brightness / weight;

  void add(HSLColor color, double contribution) {
    weight += contribution;
    hueOffset += ((color.hue - center + 180) % 360 - 180) * contribution;
    saturation += color.saturation * contribution;
    brightness += color.lightness * contribution;
  }

  HSLColor tone(double strength) {
    if (weight == 0) return const HSLColor.fromAHSL(1, 0, 0, .5);
    return HSLColor.fromAHSL(
      1,
      (center + hueOffset / weight) % 360,
      (saturation / weight * strength).clamp(0.0, 1.0),
      .5,
    );
  }
}
