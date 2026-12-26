import 'dart:async';
import 'dart:ui' as ui;

import 'package:flutter/widgets.dart';

class SoftShade extends StatefulWidget {
  const SoftShade({super.key});

  static const shadow = BoxShadow(
    color: Color(0x8c000000),
    blurRadius: 110,
    offset: Offset(0, 50),
  );
  static const _corner = Radius.circular(14);

  @override
  State<SoftShade> createState() => _SoftShadeState();
}

class _SoftShadeState extends State<SoftShade> {
  @override
  void initState() {
    super.initState();
    ShadePicture.prepare();
  }

  @override
  Widget build(BuildContext context) =>
      const CustomPaint(painter: _ShadePainter());
}

abstract final class ShadePicture {
  static final ready = ValueNotifier<ui.Image?>(null);
  static bool _asked = false;

  static const scale = 8.0;
  static final reach = (SoftShade.shadow.blurSigma * 3 / scale).ceil() * scale;
  static final middle = reach * 2 + scale;
  static final side = middle + reach * 2;

  static void prepare() {
    if (_asked) return;
    _asked = true;
    unawaited(_draw());
  }

  static Future<void> _draw() async {
    final recorder = ui.PictureRecorder();
    ui.Canvas(recorder)
      ..scale(1 / scale)
      ..drawRRect(
        RRect.fromRectAndRadius(
          Rect.fromLTWH(reach, reach, middle, middle),
          SoftShade._corner,
        ),
        SoftShade.shadow.toPaint(),
      );
    final picture = recorder.endRecording();
    final size = (side / scale).round();
    try {
      ready.value = await picture.toImage(size, size);
    } finally {
      picture.dispose();
    }
  }

  static void paint(Canvas canvas, ui.Image picture, Rect box) {
    final around = box.shift(SoftShade.shadow.offset).inflate(reach);
    final edge = picture.width / 2 - .5;
    canvas
      ..save()
      ..translate(around.left, around.top)
      ..scale(scale)
      ..drawImageNine(
        picture,
        Rect.fromLTWH(edge, edge, 1, 1),
        Rect.fromLTWH(0, 0, around.width / scale, around.height / scale),
        Paint()..filterQuality = FilterQuality.low,
      )
      ..restore();
  }
}

class _ShadePainter extends CustomPainter {
  const _ShadePainter() : super(repaint: null);

  @override
  void addListener(VoidCallback listener) =>
      ShadePicture.ready.addListener(listener);

  @override
  void removeListener(VoidCallback listener) =>
      ShadePicture.ready.removeListener(listener);

  @override
  void paint(Canvas canvas, Size size) {
    final box = Offset.zero & size;
    if (ShadePicture.ready.value case final picture?
        when size.shortestSide >= ShadePicture.reach * 2) {
      return ShadePicture.paint(canvas, picture, box);
    }
    canvas.drawRRect(
      RRect.fromRectAndRadius(
        box,
        SoftShade._corner,
      ).shift(SoftShade.shadow.offset),
      SoftShade.shadow.toPaint(),
    );
  }

  @override
  bool shouldRepaint(_ShadePainter old) => false;
}
