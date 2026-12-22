import 'dart:async';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../haptics.dart';
import '../motion.dart';
import '../scene/scene_view.dart';
import '../typography.dart';
import 'models.dart';
import 'recap.dart';
import 'shell.dart';
import 'world_paint.dart';

class StoodThere extends StatefulWidget {
  const StoodThere({
    required this.where,
    required this.setting,
    required this.moments,
    required this.choices,
    required this.chosen,
    required this.after,
    required this.meter,
    required this.choose,
    super.key,
  });
  final String where, setting, chosen;
  final List<Fields> moments;
  final List<String> choices;
  final Fields after, meter;
  final ValueChanged<String> choose;
  @override
  State<StoodThere> createState() => _StoodThereState();
}

class _StoodThereState extends State<StoodThere> {
  int seen = 1;
  Timer? next;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (MediaQuery.disableAnimationsOf(context)) {
      seen = widget.moments.length;
    } else {
      begin();
    }
  }

  void begin() {
    next?.cancel();
    next = Timer.periodic(const Duration(milliseconds: 2100), (timer) {
      if (seen >= widget.moments.length) return timer.cancel();
      setState(() => seen++);
    });
  }

  @override
  void dispose() {
    next?.cancel();
    super.dispose();
  }

  Widget picture(bool done) {
    var start = 0;
    for (var i = 0; i < seen && i < widget.moments.length; i++) {
      if (widget.moments[i]['scene'] != null) start = i;
    }
    final latest = widget.moments.elementAtOrNull(start) ?? const {};
    final scene = done
        ? widget.after['scene'] ?? latest['scene']
        : latest['scene'];
    return AnimatedSwitcher(
      duration: motion(context, 1500),
      layoutBuilder: (a, b) =>
          Stack(fit: StackFit.expand, children: [...b, ?a]),
      child: SceneView(
        scene,
        step: done ? 0 : seen - 1 - start,
        key: ValueKey(done ? -1 : start),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final safe = MediaQuery.paddingOf(context);
    final done = widget.chosen.isNotEmpty;
    final level = widget.moments
        .take(seen)
        .where((m) => m['level'] != null)
        .lastOrNull
        ?.number('level');
    return Stack(
      fit: StackFit.expand,
      children: [
        const ColoredBox(color: Colors.black),
        AnimatedFractionallySizedBox(
          duration: motion(context, 1100),
          curve: curve,
          alignment: Alignment.topCenter,
          widthFactor: 1,
          heightFactor: done ? .63 : .52,
          child: DecoratedBox(
            position: DecorationPosition.foreground,
            decoration: const BoxDecoration(
              gradient: LinearGradient(
                begin: Alignment.topCenter,
                end: Alignment.bottomCenter,
                colors: [
                  Color(0xb3000000),
                  Color(0x00000000),
                  Color(0x00000000),
                  Color(0xe6000000),
                  Color(0xff000000),
                ],
                stops: [0, .28, .74, .93, .985],
              ),
            ),
            child: picture(done),
          ),
        ),
        Positioned(
          left: 70,
          right: 22,
          top: safe.top + 8,
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text(widget.where, style: type(16, weight: FontWeight.w700)),
              Text(
                widget.setting,
                style: type(13.5, color: const Color(0xffd8cfcf)),
              ),
            ],
          ),
        ),
        if (widget.meter.isNotEmpty && level != null)
          Positioned(
            left: 16,
            top: safe.top + 62,
            child: AnimatedOpacity(
              duration: motion(context, 600),
              opacity: done ? 0 : 1,
              child: PressureMeter(widget.meter, level),
            ),
          ),
        Positioned(
          left: 22,
          right: 22,
          bottom: safe.bottom + 14,
          child: AnimatedSwitcher(
            duration: motion(context, 700),
            layoutBuilder: (a, b) =>
                Stack(alignment: Alignment.bottomLeft, children: [...b, ?a]),
            child: done ? _after(context) : _before(context),
          ),
        ),
      ],
    );
  }

  Widget _before(BuildContext context) => Column(
    key: const ValueKey('before'),
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      Text(
        'This is all you know',
        style: type(
          28,
          book: true,
          weight: FontWeight.w500,
          tracking: -.3,
          height: 1.1,
        ),
      ),
      const SizedBox(height: 12),
      for (final (i, m) in widget.moments.indexed)
        AnimatedOpacity(
          duration: motion(context, 700),
          opacity: i < seen ? 1 : 0,
          child: Padding(
            padding: const EdgeInsets.only(bottom: 9),
            child: Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              spacing: 12,
              children: [
                Padding(
                  padding: const EdgeInsets.only(top: 7),
                  child: AnimatedContainer(
                    duration: motion(context, 700),
                    width: 7,
                    height: 7,
                    decoration: BoxDecoration(
                      color: i == seen - 1
                          ? BookTint.of(context).accent
                          : const Color(0x66ffffff),
                      shape: BoxShape.circle,
                    ),
                  ),
                ),
                Expanded(
                  child: Text(
                    m.text('text'),
                    style: type(
                      16,
                      color: const Color(0xffece5e4),
                      height: 1.34,
                    ),
                  ),
                ),
              ],
            ),
          ),
        ),
      const SizedBox(height: 10),
      for (final (i, c) in widget.choices.indexed) ...[
        if (i > 0) const SizedBox(height: 10),
        BigButton(c, () {
          Haptics.commit();
          widget.choose(c);
        }, quiet: true),
      ],
    ],
  );

  Widget _after(BuildContext context) => Column(
    key: const ValueKey('after'),
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      Text(
        widget.after.text(
          widget.chosen == widget.after.text('same') ? 'matched' : 'differed',
        ),
        style: type(
          28,
          book: true,
          weight: FontWeight.w500,
          tracking: -.3,
          height: 1.12,
        ),
      ),
      const SizedBox(height: 10),
      Reveal(
        widget.after.text('what'),
        delay: 900,
        style: type(
          18,
          book: true,
          color: const Color(0xffece5e4),
          height: 1.42,
        ),
      ),
      const SizedBox(height: 12),
      Text(
        widget.after.text('source'),
        style: type(13, color: cardQuiet, height: 1.35),
      ),
      const SizedBox(height: 16),
      BigButton('Stand there again', () {
        setState(() => seen = 1);
        begin();
        widget.choose('');
      }, quiet: true),
    ],
  );
}

class PressureMeter extends StatelessWidget {
  const PressureMeter(this.meter, this.level, {super.key});
  final Fields meter;
  final double level;

  @override
  Widget build(BuildContext context) {
    final full = math.max(1.0, meter.number('of', 1));
    return TweenAnimationBuilder<double>(
      tween: Tween(begin: level, end: level),
      duration: motion(context, 1100),
      curve: Curves.easeInOutCubic,
      builder: (context, now, _) {
        final part = (now / full).clamp(0.0, 1.0);
        final press = meter.flag('rising') ? part : 1 - part;
        final color = Color.lerp(
          const Color(0xfff4e6cf),
          const Color(0xffff5a48),
          press,
        )!;
        return DecoratedBox(
          decoration: BoxDecoration(
            color: const Color(0xb3100c14),
            borderRadius: BorderRadius.circular(36),
          ),
          child: Padding(
            padding: const EdgeInsets.fromLTRB(5, 5, 20, 5),
            child: Row(
              mainAxisSize: MainAxisSize.min,
              spacing: 12,
              children: [
                Ambient(
                  seconds: 2,
                  builder: (context, turn, _) => CustomPaint(
                    painter: _Ring(part, color, press * (.5 + .5 * wave(turn))),
                    child: SizedBox.square(
                      dimension: 58,
                      child: Center(
                        child: Text(
                          '${now.round()}',
                          style: type(
                            21,
                            weight: FontWeight.w700,
                            tracking: -.6,
                          ),
                        ),
                      ),
                    ),
                  ),
                ),
                Text(
                  meter.text('label'),
                  style: type(14, weight: FontWeight.w600, color: color),
                ),
              ],
            ),
          ),
        );
      },
    );
  }
}

class _Ring extends CustomPainter {
  const _Ring(this.part, this.color, this.beat);
  final double part, beat;
  final Color color;

  @override
  void paint(Canvas canvas, Size size) {
    final middle = size.center(Offset.zero), r = size.width / 2 - 4;
    canvas
      ..drawCircle(middle, r, Paint()..color = const Color(0x8c0a0810))
      ..drawCircle(middle, r, linePaint(const Color(0x33ffffff), 4))
      ..drawArc(
        Rect.fromCircle(center: middle, radius: r),
        -math.pi / 2,
        math.pi * 2 * part,
        false,
        glowPaint(color.withValues(alpha: .35 + .5 * beat), 6, 6),
      )
      ..drawArc(
        Rect.fromCircle(center: middle, radius: r),
        -math.pi / 2,
        math.pi * 2 * part,
        false,
        linePaint(color, 4),
      );
  }

  @override
  bool shouldRepaint(_Ring old) =>
      old.part != part || old.color != color || old.beat != beat;
}
