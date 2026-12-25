import 'dart:async';
import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

import '../book_cloth.dart';
import '../cover_colors.dart';
import '../typography.dart';

class BookLook {
  BookLook({
    required this.cover,
    required this.aura,
    required this.hue,
    required this.sizes,
    required this.place,
    required this.printed,
    required this.shade,
  }) : tall = cover.height / cover.width,
       deep = printed ? .17 : .16 {
    final whole = sizes.fold(0.0, (a, b) => a + b);
    var at = 0.0;
    for (final size in sizes) {
      starts.add(at / whole);
      at += size;
    }
    starts.add(1);
  }

  final ui.Image cover, aura, shade;
  final HSLColor hue;
  final List<double> sizes;
  final double place;
  final bool printed;
  final double tall, deep;
  final starts = <double>[];

  static const board = .013, over = .016;

  int get chapters => sizes.length;

  int chapterAt(double through) {
    for (var i = 0; i < chapters; i++) {
      if (through < starts[i + 1]) return i + 1;
    }
    return chapters;
  }

  double middleOf(int chapter) => (starts[chapter - 1] + starts[chapter]) / 2;

  Color cloth(double light) => hue
      .withSaturation((hue.saturation * .55).clamp(0, .5))
      .withLightness(light)
      .toColor();

  Color ground({required bool dark}) => dark
      ? hue
            .withSaturation((hue.saturation * .5).clamp(0, .42))
            .withLightness(.075)
            .toColor()
      : hue
            .withSaturation((hue.saturation * .6).clamp(0, .5))
            .withLightness(.93)
            .toColor();

  static Future<BookLook> of({
    required String title,
    required String author,
    required List<double> sizes,
    required double place,
    String? asset,
  }) async {
    final cover = asset == null
        ? await _bound(title, author)
        : await _picture(asset);
    final colors = await CoverColors.resolve(cover, cover);
    return BookLook(
      cover: cover,
      aura: await _soft(cover),
      shade: await _shade(),
      hue: colors?.primary ?? const HSLColor.fromAHSL(1, 30, 0, .5),
      sizes: sizes,
      place: place,
      printed: asset != null,
    );
  }

  static Future<ui.Image> _picture(String asset) async {
    final data = await rootBundle.load(asset);
    final codec = await ui.instantiateImageCodec(
      data.buffer.asUint8List(),
      targetWidth: 760,
    );
    return (await codec.getNextFrame()).image;
  }

  static const shadeEdge = .25;
  static Future<ui.Image> _shade() {
    const size = 128.0;
    final recorder = ui.PictureRecorder();
    Canvas(recorder).drawRect(
      const Rect.fromLTWH(0, 0, size, size).deflate(size * shadeEdge),
      Paint()
        ..color = const Color(0x8c000000)
        ..maskFilter = const MaskFilter.blur(BlurStyle.normal, 8),
    );
    return recorder.endRecording().toImage(size.toInt(), size.toInt());
  }

  static Future<ui.Image> _soft(ui.Image cover) async {
    var small = cover;
    var from = Rect.fromLTWH(0, 0, cover.width * 1, cover.height * .72);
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

  static Future<ui.Image> _bound(String title, String author) {
    const wide = 760.0, tall = 1140.0;
    final cloth = BookCloth.of(title);
    final recorder = ui.PictureRecorder();
    final canvas = Canvas(recorder);
    const whole = Rect.fromLTWH(0, 0, wide, tall);
    canvas.drawRect(whole, Paint()..shader = cloth.face.createShader(whole));
    final foil = Paint()
      ..color = cloth.foil.withValues(alpha: .8)
      ..style = PaintingStyle.stroke
      ..strokeWidth = 3;
    canvas.drawRect(whole.deflate(52), foil);
    TextPainter words(String said, double size, FontWeight weight) =>
        TextPainter(
          text: TextSpan(
            text: said,
            style: type(
              size,
              weight: weight,
              color: cloth.foil,
              height: 1.12,
              tracking: -size * .025,
            ),
          ),
          textAlign: TextAlign.center,
          textDirection: TextDirection.ltr,
        )..layout(minWidth: wide - 200, maxWidth: wide - 200);
    var size = 96.0;
    var name = words(title, size, FontWeight.w700);
    while (name.height > 520 && size > 40) {
      size -= 8;
      name = words(title, size, FontWeight.w700);
    }
    name.paint(canvas, const Offset(100, 210));
    final by = words(author, 44, FontWeight.w500);
    by.paint(canvas, Offset(100, tall - 170 - by.height));
    return recorder.endRecording().toImage(wide.toInt(), tall.toInt());
  }

  static double grain(int i) {
    final wave = math.sin(i * 127.1 + 311.7) * 43758.5453;
    return wave - wave.floorToDouble();
  }

  void dispose() {
    cover.dispose();
    aura.dispose();
    shade.dispose();
  }
}
