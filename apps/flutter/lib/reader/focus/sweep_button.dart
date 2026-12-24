import 'package:material_ui/material_ui.dart';

import '../../kit.dart';

class SweepButton extends StatelessWidget {
  const SweepButton(
    this.label, {
    required this.sweep,
    required this.run,
    this.glyph = true,
    super.key,
  });
  final String label;
  final Animation<double> sweep;
  final VoidCallback run;
  final bool glyph;
  static const height = 60.0;

  Widget _face(Color ink) => Center(
    child: Padding(
      padding: const EdgeInsets.symmetric(horizontal: 18),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          if (glyph) ...[
            CustomPaint(size: const Size.square(15), painter: _Play(ink)),
            gap(10),
          ],
          Flexible(
            child: text(
              label,
              18,
              weight: FontWeight.w600,
              tracking: -.3,
              lines: 1,
              color: ink,
              phone: PhoneText.body,
            ),
          ),
        ],
      ),
    ),
  );

  @override
  Widget build(BuildContext context) {
    final light = Tones.of(context) == Tones.paper;
    final fill = light ? Colors.black : Colors.white;
    final over = light ? Colors.white : Colors.black;
    return Press(
      label,
      run,
      GlassSurface(
        overArtwork: true,
        child: SizedBox(
          height: height,
          child: Stack(
            fit: StackFit.expand,
            children: [
              _face(fill),
              ClipRect(
                clipper: _Swept(sweep, Directionality.of(context)),
                child: ColoredBox(
                  color: fill.withValues(alpha: .94),
                  child: _face(over),
                ),
              ),
            ],
          ),
        ),
      ),
      grow: false,
    );
  }
}

class _Swept extends CustomClipper<Rect> {
  _Swept(this.sweep, this.direction) : super(reclip: sweep);
  final Animation<double> sweep;
  final TextDirection direction;

  @override
  Rect getClip(Size size) {
    final width = size.width * sweep.value;
    return direction == TextDirection.ltr
        ? Rect.fromLTWH(0, 0, width, size.height)
        : Rect.fromLTWH(size.width - width, 0, width, size.height);
  }

  @override
  bool shouldReclip(_Swept old) =>
      old.sweep != sweep || old.direction != direction;
}

class _Play extends CustomPainter {
  const _Play(this.ink);
  final Color ink;

  @override
  void paint(Canvas canvas, Size size) {
    final d = size.shortestSide;
    canvas.scale(d, d);
    canvas.drawPath(
      Path()
        ..moveTo(.12, .16)
        ..quadraticBezierTo(.12, 0, .28, .08)
        ..lineTo(.90, .41)
        ..quadraticBezierTo(1.05, .50, .90, .59)
        ..lineTo(.28, .92)
        ..quadraticBezierTo(.12, 1, .12, .84)
        ..close(),
      Paint()..color = ink,
    );
  }

  @override
  bool shouldRepaint(_Play old) => old.ink != ink;
}

class HoldGlyph extends CustomPainter {
  const HoldGlyph(this.ink);
  final Color ink;

  @override
  void paint(Canvas canvas, Size size) {
    final bar = size.width * .29, corner = Radius.circular(size.width * .09);
    for (final left in [size.width * .1, size.width * .61]) {
      canvas.drawRRect(
        RRect.fromRectAndRadius(
          Rect.fromLTWH(left, size.height * .04, bar, size.height * .92),
          corner,
        ),
        Paint()..color = ink,
      );
    }
  }

  @override
  bool shouldRepaint(HoldGlyph old) => old.ink != ink;
}
