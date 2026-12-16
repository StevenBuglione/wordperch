import 'dart:math' as math;
import 'package:flutter/material.dart';
import '../../kit.dart';

/// The same 23 bars, envelope and timing as the Kotlin TalkWave.
class TalkWave extends StatefulWidget {
  const TalkWave(this.moving, {super.key});
  final bool moving;
  @override
  State<TalkWave> createState() => _Wave();
}

class _Wave extends State<TalkWave> with SingleTickerProviderStateMixin {
  late final clock = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 1400),
  );
  @override
  void dispose() {
    clock.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final live = widget.moving && !MediaQuery.disableAnimationsOf(context);
    if (live && !clock.isAnimating) clock.repeat();
    if (!live && clock.isAnimating) clock.stop();
    final colors = Tones.of(context);
    final tide = switch (colors) {
      Tones.paper => const Color(0xff1f7376),
      Tones.dark => const Color(0xff6fc7c9),
      Tones.contrast => const Color(0xff9aeef0),
    };
    return Container(
      width: double.infinity,
      height: 132,
      decoration: BoxDecoration(
        borderRadius: BorderRadius.circular(26),
        gradient: RadialGradient(
          radius: 1.3,
          colors: [tide.withValues(alpha: .18), colors.control],
        ),
      ),
      child: TweenAnimationBuilder<double>(
        tween: Tween(end: widget.moving ? 1 : 0),
        duration: motion(context, 180),
        builder: (_, value, _) =>
            CustomPaint(painter: _Bars(clock, live, value, tide)),
      ),
    );
  }
}

class _Bars extends CustomPainter {
  _Bars(this.clock, this.live, this.calm, this.tide) : super(repaint: clock);
  final Animation<double> clock;
  final bool live;
  final double calm;
  final Color tide;
  @override
  void paint(Canvas canvas, Size size) {
    const count = 23;
    final gap = size.width * .012, span = size.width * .66;
    final w = (span - gap * (count - 1)) / count;
    final ink = Paint();
    for (var i = 0; i < count; i++) {
      final shape = math.sin(math.pi * (i + .5) / count);
      final pulse = live
          ? 0.55 + .45 * math.sin(clock.value * 2 * math.pi + i * .7)
          : .8;
      final level = .16 + .84 * shape * (.3 + .7 * calm * pulse);
      final h = size.height * .62 * level;
      final rect = Rect.fromLTWH(
        (size.width - span) / 2 + i * (w + gap),
        (size.height - h) / 2,
        w,
        h,
      );
      ink.color = i > count * .7 ? tide.withValues(alpha: .45) : tide;
      canvas.drawRRect(
        RRect.fromRectAndRadius(rect, Radius.circular(w / 2)),
        ink,
      );
    }
  }

  @override
  bool shouldRepaint(_Bars old) =>
      old.live != live || old.calm != calm || old.tide != tide;
}
