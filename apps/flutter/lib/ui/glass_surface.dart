import 'dart:ui' as ui;

import 'package:flutter/material.dart';

import 'access_scope.dart';
import 'tones.dart';

class GlassSurface extends StatelessWidget {
  const GlassSurface({
    super.key,
    required this.child,
    this.radius = 100,
    this.overArtwork = false,
  });
  final Widget child;
  final bool overArtwork;
  final double radius;

  static Color selection(BuildContext context) => switch (Tones.of(context)) {
    Tones.paper => const Color(0xff0057a8),
    Tones.contrast => Colors.white,
    _ => phoneTint,
  };

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final clear =
        !AccessScope.opaque(context) &&
        tone != Tones.contrast &&
        !MediaQuery.highContrastOf(context);
    final light = tone == Tones.paper;
    final corners = BorderRadius.circular(radius);
    final vibrant = overArtwork && clear && tone == Tones.phoneDark;
    final blur = ui.ImageFilter.blur(sigmaX: 15, sigmaY: 15);
    final panel = DecoratedBox(
      decoration: BoxDecoration(
        gradient: LinearGradient(
          begin: Alignment.topLeft,
          end: Alignment.bottomRight,
          colors: clear
              ? light
                    ? const [Color(0xeafffefb), Color(0xdde7e5df)]
                    : vibrant
                    ? const [Color(0x9f202023), Color(0xa2161619)]
                    : const [Color(0x9228282b), Color(0x991b1b1e)]
              : [tone.raised, tone.raised],
        ),
      ),
      child: child,
    );
    return DecoratedBox(
      decoration: BoxDecoration(
        borderRadius: corners,
        boxShadow: const [
          BoxShadow(
            color: Color(0x30000000),
            blurRadius: 18,
            offset: Offset(0, 5),
          ),
        ],
      ),
      child: ClipRRect(
        borderRadius: corners,
        child: CustomPaint(
          foregroundPainter: _EdgeLight(radius, light, clear),
          child: clear
              ? BackdropFilter(
                  filter: vibrant
                      ? ui.ImageFilter.compose(inner: blur, outer: _coverColor)
                      : blur,
                  child: panel,
                )
              : panel,
        ),
      ),
    );
  }
}

const _coverColor = ColorFilter.matrix([
  1.71,
  -.64,
  -.07,
  0,
  0,
  -.19,
  1.26,
  -.07,
  0,
  0,
  -.19,
  -.64,
  1.83,
  0,
  0,
  0,
  0,
  0,
  1,
  0,
]);

class _EdgeLight extends CustomPainter {
  const _EdgeLight(this.radius, this.light, this.clear);
  final double radius;
  final bool light, clear;
  @override
  void paint(Canvas canvas, Size size) {
    final bounds = Offset.zero & size;
    final color = light ? Colors.black : Colors.white;
    final paint = Paint()
      ..style = PaintingStyle.stroke
      ..strokeWidth = .85;
    if (clear) {
      paint.shader = LinearGradient(
        begin: Alignment.topLeft,
        end: Alignment.bottomRight,
        colors: [
          for (final a in [light ? .18 : .45, .06, .22, .05, .28])
            color.withValues(alpha: a),
        ],
      ).createShader(bounds);
    } else {
      paint.color = color.withValues(alpha: .65);
    }
    canvas.drawRRect(
      RRect.fromRectAndRadius(bounds.deflate(.5), Radius.circular(radius)),
      paint,
    );
  }

  @override
  bool shouldRepaint(_EdgeLight old) =>
      old.light != light || old.clear != clear || old.radius != radius;
}
