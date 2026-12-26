import 'package:material_ui/material_ui.dart';

import 'motion.dart';
import 'press.dart';
import 'symbol_view.dart';
import 'tones.dart';

enum TransportMark { previous, play, pause, next }

class PhoneTransport extends StatelessWidget {
  const PhoneTransport(
    this.label,
    this.mark,
    this.run, {
    this.mini = false,
    this.size,
    this.symbol,
    super.key,
  });
  final String label;
  final TransportMark mark;
  final VoidCallback run;
  final bool mini;
  final double? size;
  final WpSymbol? symbol;

  @override
  Widget build(BuildContext context) {
    final ink = Tones.of(context).ink;
    final across = size ?? (mini ? 22.0 : 40.0);
    return Press(
      label,
      run,
      SizedBox.square(
        dimension: mini ? 48 : 60,
        child: Center(
          child: AnimatedSwitcher(
            duration: motion(context, 165),
            switchInCurve: Curves.easeOutCubic,

            transitionBuilder: (child, value) => ScaleTransition(
              scale: Tween(begin: .74, end: 1.0).animate(value),
              child: child,
            ),
            layoutBuilder: (current, previous) =>
                current ?? const SizedBox.shrink(),
            child: switch (symbol) {
              final symbol? => SymbolView(symbol, size: across, color: ink),
              null => CustomPaint(
                key: ValueKey(mark),
                size: Size.square(across),
                painter: _TransportPainter(mark, ink),
              ),
            },
          ),
        ),
      ),
    );
  }
}

class _TransportPainter extends CustomPainter {
  const _TransportPainter(this.mark, this.ink);
  final TransportMark mark;
  final Color ink;

  @override
  void paint(Canvas canvas, Size size) {
    final fill = Paint()..color = ink;
    canvas.scale(size.width / 40);
    if (mark == TransportMark.pause) {
      for (final x in [6.0, 23.0]) {
        canvas.drawRRect(
          RRect.fromRectAndRadius(
            Rect.fromLTWH(x, 3, 11, 34),
            const Radius.circular(3.4),
          ),
          fill,
        );
      }
      return;
    }
    final triangle = Path()
      ..moveTo(6, 7)
      ..cubicTo(6, 3, 9, 1.4, 12.4, 3.4)
      ..lineTo(35, 16.5)
      ..cubicTo(38.2, 18.4, 38.2, 21.6, 35, 23.5)
      ..lineTo(12.4, 36.6)
      ..cubicTo(9, 38.6, 6, 37, 6, 33)
      ..close();
    if (mark == TransportMark.play) {
      canvas.drawPath(triangle, fill);
      return;
    }
    if (mark == TransportMark.previous) {
      canvas.translate(40, 0);
      canvas.scale(-1, 1);
    }
    canvas.translate(-2.7, 7.2);
    canvas.scale(.62, .64);
    canvas.drawPath(triangle, fill);
    canvas.translate(29.8, 0);
    canvas.drawPath(triangle, fill);
  }

  @override
  bool shouldRepaint(_TransportPainter old) =>
      old.mark != mark || old.ink != ink;
}
