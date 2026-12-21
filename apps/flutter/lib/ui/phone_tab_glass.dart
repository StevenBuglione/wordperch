import 'dart:ui' as ui;

import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';

class PhoneTabGlass extends StatelessWidget {
  const PhoneTabGlass({required this.size, required this.lift, super.key});

  final Size size;
  final double lift;

  @override
  Widget build(BuildContext context) {
    final surface = CustomPaint(
      painter: _LensLight(lift),
      child: const SizedBox.expand(),
    );
    final gain = !kIsWeb && defaultTargetPlatform == TargetPlatform.iOS
        ? const Interval(.32, 1, curve: Curves.easeOut).transform(lift)
        : lift;
    if (gain == 0) return surface;
    return RepaintBoundary(
      child: ClipRRect(
        borderRadius: BorderRadius.circular(size.height / 2),
        child: Stack(
          fit: StackFit.expand,
          children: [
            BackdropFilter(filter: _magnify(size, gain), child: surface),
            if (gain > .25)
              ClipPath(
                clipper: _Crests(gain),
                child: BackdropFilter(
                  filter: _refract(size, gain),
                  child: const ColoredBox(color: Color(0x53020a16)),
                ),
              ),
          ],
        ),
      ),
    );
  }
}

const _crest = Interval(.25, 1, curve: Curves.easeOut);

class _Crests extends CustomClipper<Path> {
  const _Crests(this.lift);
  final double lift;

  @override
  Path getClip(Size size) {
    final factor = _crest.transform(lift);
    final depth = size.height * .056;
    final path = Path();
    for (final y in [depth * .80, size.height - depth * .80]) {
      path.addOval(
        Rect.fromCenter(
          center: Offset(size.width / 2, y),
          width: size.width * .43 * factor,
          height: depth * factor,
        ),
      );
    }
    return path;
  }

  @override
  bool shouldReclip(_Crests old) => old.lift != lift;
}

ui.ImageFilter _refract(Size size, double lift) {
  final center = size.center(Offset.zero);
  final amount = .29 * _crest.transform(lift);
  final matrix = Matrix4.translationValues(
    center.dx * amount,
    center.dy * amount,
    0,
  )..scaleByDouble(1 - amount, 1 - amount, 1, 1);
  return ui.ImageFilter.matrix(
    matrix.storage,
    filterQuality: FilterQuality.low,
  );
}

class _LensLight extends CustomPainter {
  const _LensLight(this.lift);

  final double lift;

  @override
  void paint(Canvas canvas, Size size) {
    final rect = Offset.zero & size;
    final radius = Radius.circular(size.height / 2);
    final rim = RRect.fromRectAndRadius(rect.deflate(.5), radius);
    Color tone(int start, int end) =>
        Color.lerp(Color(start), Color(end), lift)!;
    final paint = Paint()
      ..shader = LinearGradient(
        begin: Alignment.topCenter,
        end: Alignment.bottomCenter,
        colors: [
          tone(0x6b12141b, 0x17ffffff),
          tone(0x87131418, 0x03030c12),
          tone(0xa00b0f13, 0x10061220),
          tone(0x7e111721, 0x14ffffff),
        ],
        stops: const [0, .13, .87, 1],
      ).createShader(rect);
    canvas.drawRRect(rim, paint);
  }

  @override
  bool shouldRepaint(_LensLight old) => lift != old.lift;
}

ui.ImageFilter _magnify(Size size, double lift) {
  final gain = .26 * lift;
  final center = size.center(Offset.zero);
  final matrix = Matrix4.translationValues(
    -center.dx * gain,
    -center.dy * gain,
    0,
  )..scaleByDouble(1 + gain, 1 + gain, 1, 1);
  final boost = 1 + .30 * lift;
  final gray = .053 * lift;
  return ui.ImageFilter.compose(
    inner: ui.ImageFilter.matrix(
      matrix.storage,
      filterQuality: FilterQuality.low,
    ),
    outer: ColorFilter.matrix([
      boost - gray,
      -gray,
      -gray,
      0,
      0,
      -gray,
      boost - gray,
      -gray,
      0,
      0,
      -gray,
      -gray,
      boost - gray,
      0,
      0,
      0,
      0,
      0,
      1,
      0,
    ]),
  );
}

class PhoneTabEdge extends StatelessWidget {
  const PhoneTabEdge({required this.size, required this.lift, super.key});

  final Size size;
  final double lift;

  @override
  Widget build(BuildContext context) {
    return CustomPaint(painter: _LensEdge(lift), size: size);
  }
}

class _LensEdge extends CustomPainter {
  const _LensEdge(this.lift);

  final double lift;

  @override
  void paint(Canvas canvas, Size size) {
    final rect = Offset.zero & size;
    final edge = RRect.fromRectAndRadius(
      rect,
      Radius.circular(size.height / 2),
    );
    final light = Paint()
      ..style = PaintingStyle.stroke
      ..strokeWidth = 1
      ..shader = ui.Gradient.linear(
        rect.topCenter,
        rect.bottomCenter,
        [
          Colors.white.withValues(alpha: .31 * lift),
          Colors.black.withValues(alpha: .28 * lift),
          Colors.black.withValues(alpha: .31 * lift),
          Colors.white.withValues(alpha: .26 * lift),
        ],
        const [0, .10, .88, 1],
      );
    canvas.drawRRect(edge.deflate(.5), light);
    if (lift <= .25) return;
    final cap = size.width * .34 * _crest.transform(lift);
    final depth = size.height * .088;
    for (final y in [depth * .51, size.height - depth * .51]) {
      final transform = Matrix4.translationValues(rect.center.dx, y, 0)
        ..scaleByDouble(cap, depth, 1, 1);
      final band = ui.Gradient.radial(
        Offset.zero,
        1,
        [
          const Color(0xff04090f).withValues(alpha: .21 * lift),
          const Color(0xff071425).withValues(alpha: .17 * lift),
          const Color(0xff66c1ff).withValues(alpha: .18 * lift),
          const Color(0xffb0ffd3).withValues(alpha: .22 * lift),
          Colors.transparent,
        ],
        const [0, .46, .59, .69, 1],
        TileMode.clamp,
        transform.storage,
      );
      canvas.drawRRect(edge, Paint()..shader = band);
    }
  }

  @override
  bool shouldRepaint(_LensEdge old) => lift != old.lift;
}
