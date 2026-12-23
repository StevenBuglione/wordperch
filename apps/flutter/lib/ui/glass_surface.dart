import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

import 'access_scope.dart';
import 'phone_glass.dart';
import 'tones.dart';

const glassShadow = [
  BoxShadow(color: Color(0x30000000), blurRadius: 18, offset: Offset(0, 5)),
];

LinearGradient glassTint(Tones tone, {required bool clear}) => LinearGradient(
  begin: Alignment.topLeft,
  end: Alignment.bottomRight,
  colors: clear
      ? tone == Tones.paper
            ? const [Color(0xeafffefb), Color(0xdde7e5df)]
            : const [Color(0x9228282b), Color(0x991b1b1e)]
      : [tone.raised, tone.raised],
);

bool clearGlass(BuildContext context) =>
    !AccessScope.opaque(context) &&
    Tones.of(context) != Tones.contrast &&
    !MediaQuery.highContrastOf(context);

class GlassSurface extends StatelessWidget {
  const GlassSurface({
    super.key,
    required this.child,
    this.radius = 100,
    this.overArtwork = false,
  }) : _dock = false;
  const GlassSurface.dock({super.key, required this.child, this.radius = 100})
    : _dock = true,
      overArtwork = true;
  final bool _dock;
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
    final clear = clearGlass(context);
    final light = tone == Tones.paper;
    if (clear && tone == Tones.phoneDark) {
      return PhoneGlass(
        radius: radius,
        overArtwork: overArtwork,
        dock: _dock,
        child: child,
      );
    }
    final corners = BorderRadius.circular(radius);
    final blur = ui.ImageFilter.blur(sigmaX: 15, sigmaY: 15);
    final panel = DecoratedBox(
      decoration: BoxDecoration(gradient: glassTint(tone, clear: clear)),
      child: child,
    );
    return DecoratedBox(
      decoration: BoxDecoration(borderRadius: corners, boxShadow: glassShadow),
      child: ClipRRect(
        borderRadius: corners,
        child: CustomPaint(
          foregroundPainter: EdgeLight(radius, light, clear),
          child: clear ? BackdropFilter(filter: blur, child: panel) : panel,
        ),
      ),
    );
  }
}

class EdgeLight extends CustomPainter {
  const EdgeLight(this.radius, this.light, this.clear);
  final double radius;
  final bool light, clear;
  @override
  void paint(Canvas canvas, Size size) =>
      draw(canvas, Offset.zero & size, radius, light: light, clear: clear);

  static void draw(
    Canvas canvas,
    Rect bounds,
    double radius, {
    required bool light,
    required bool clear,
  }) {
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
  bool shouldRepaint(EdgeLight old) =>
      old.light != light || old.clear != clear || old.radius != radius;
}
