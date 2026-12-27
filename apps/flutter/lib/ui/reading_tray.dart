import 'package:material_ui/material_ui.dart';

import 'motion.dart';

Widget readingResize(Duration duration, {required Widget child}) =>
    duration == Duration.zero
    ? child
    : AnimatedSize(
        alignment: Alignment.topCenter,
        duration: duration,
        curve: curve,
        child: child,
      );

class ReadingThumb extends SliderComponentShape {
  const ReadingThumb({required this.animate, this.fill});
  final bool animate;
  final Color? fill;

  @override
  Size getPreferredSize(bool isEnabled, bool isDiscrete) => const Size(36, 22);

  @override
  void paint(
    PaintingContext context,
    Offset center, {
    required Animation<double> activationAnimation,
    required Animation<double> enableAnimation,
    required bool isDiscrete,
    required TextPainter labelPainter,
    required RenderBox parentBox,
    required SliderThemeData sliderTheme,
    required TextDirection textDirection,
    required double value,
    required double textScaleFactor,
    required Size sizeWithOverflow,
  }) {
    final contact = animate ? activationAnimation.value : 0.0;
    final bounds = Rect.fromCenter(
      center: center,
      width: 36 + 6 * contact,
      height: 22 + 6 * contact,
    );
    final thumb = RRect.fromRectAndRadius(bounds, const Radius.circular(18));
    context.canvas.drawShadow(
      Path()..addRRect(thumb),
      const Color(0x66000000),
      3,
      false,
    );
    context.canvas.drawRRect(
      thumb,
      Paint()..color = fill ?? sliderTheme.thumbColor!,
    );
    if (fill != null) {
      context.canvas.drawRRect(
        thumb.deflate(.25),
        Paint()
          ..color = const Color(0x29000000)
          ..style = PaintingStyle.stroke
          ..strokeWidth = .5,
      );
    }
  }
}
