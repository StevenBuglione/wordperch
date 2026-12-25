import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../kit.dart';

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
      Tones.dark ||
      Tones.phoneDark ||
      Tones.couch ||
      Tones.focused => const Color(0xff6fc7c9),
      Tones.contrast => const Color(0xff9aeef0),
    };
    return RepaintBoundary(
      child: Container(
        width: double.infinity,
        height: 118,
        decoration: BoxDecoration(
          gradient: RadialGradient(
            radius: .6,
            colors: [
              tide.withValues(alpha: widget.moving ? .19 : .09),
              tide.withValues(alpha: 0),
            ],
          ),
        ),
        child: TweenAnimationBuilder<double>(
          tween: Tween(end: widget.moving ? 1 : 0),
          duration: motion(context, 180),
          builder: (_, value, _) =>
              CustomPaint(painter: _Bars(clock, live, value, tide)),
        ),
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
    const count = 33;
    final gap = size.width * .009, span = size.width * .72;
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
      ink.color = tide.withValues(alpha: .35 + .65 * shape);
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
