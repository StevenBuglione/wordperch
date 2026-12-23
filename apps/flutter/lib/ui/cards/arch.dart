import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../haptics.dart';
import '../motion.dart';
import '../typography.dart';
import 'mind_kit.dart';
import 'models.dart';
import 'shell.dart';

class ArgumentHall extends StatefulWidget {
  const ArgumentHall({
    required this.claim,
    required this.reasons,
    required this.ground,
    required this.pulled,
    required this.pull,
    super.key,
  });
  final String claim;
  final List<Fields> reasons;
  final Fields ground;
  final int pulled;
  final ValueChanged<int> pull;
  @override
  State<ArgumentHall> createState() => _ArgumentHallState();
}

class _ArgumentHallState extends State<ArgumentHall>
    with SingleTickerProviderStateMixin {
  late final move = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 1900),
    value: 1,
  );
  int last = -1;
  double drag = 0;
  int grip = -1;

  @override
  void didUpdateWidget(ArgumentHall old) {
    super.didUpdateWidget(old);
    if (old.pulled == widget.pulled) return;
    last = old.pulled;
    drag = 0;
    grip = -1;
    move.duration = motion(context, 1900);
    move.forward(from: 0);
  }

  @override
  void dispose() {
    move.dispose();
    super.dispose();
  }

  int hit(Offset p, Size size) {
    final hall = _Hall.plan(size, widget.reasons.length);
    if (hall.ground.inflate(8).contains(p)) return widget.reasons.length;
    for (final (i, c) in hall.columns.indexed) {
      if (c.inflate(8).contains(p)) return i;
    }
    return -1;
  }

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) {
      final size = Size(box.maxWidth, box.maxHeight - 112);
      final gone = widget.pulled;
      final note = gone < 0
          ? 'Tap a pillar, or drag it out, to see what it was holding up.'
          : gone < widget.reasons.length
          ? widget.reasons[gone].text('without')
          : widget.ground.text('without');
      return Column(
        children: [
          GestureDetector(
            behavior: HitTestBehavior.opaque,
            onTapUp: (d) {
              final i = hit(d.localPosition, size);
              if (i < 0) return;
              Haptics.commit();
              widget.pull(i == gone ? -1 : i);
            },
            onPanStart: (d) =>
                grip = gone < 0 ? hit(d.localPosition, size) : -1,
            onPanUpdate: (d) {
              if (grip < 0) return;
              setState(() => drag += d.delta.dy.abs() + d.delta.dx.abs() * .6);
              if (drag > 90) {
                final i = grip;
                grip = -1;
                Haptics.commit();
                widget.pull(i);
              }
            },
            onPanEnd: (_) => setState(() {
              drag = 0;
              grip = -1;
            }),
            child: AnimatedBuilder(
              animation: move,
              builder: (context, _) => CustomPaint(
                size: size,
                painter: _HallPainter(
                  widget.claim,
                  widget.reasons,
                  widget.ground,
                  gone,
                  last,
                  move.value,
                  grip,
                  drag,
                  BookTint.of(context),
                ),
              ),
            ),
          ),
          SizedBox(
            height: 112,
            child: Padding(
              padding: const EdgeInsets.fromLTRB(24, 6, 24, 0),
              child: AnimatedSwitcher(
                duration: motion(context, 500),
                child: Align(
                  key: ValueKey(note),
                  alignment: Alignment.topLeft,
                  child: Text(
                    note,
                    style: type(
                      gone < 0 ? 16 : 19,
                      book: gone >= 0,
                      weight: gone < 0 ? FontWeight.w400 : FontWeight.w500,
                      color: gone < 0 ? cardQuiet : Colors.white,
                      height: 1.32,
                    ),
                  ),
                ),
              ),
            ),
          ),
        ],
      );
    },
  );
}

class _Hall {
  _Hall(this.slab, this.columns, this.ground);
  final Rect slab, ground;
  final List<Rect> columns;

  static _Hall plan(Size size, int n) {
    const side = 26.0;
    final wide = size.width - side * 2;
    final base = Rect.fromLTWH(side - 8, size.height - 92, wide + 16, 66);
    final slab = Rect.fromLTWH(side - 8, 30, wide + 16, 104);
    final span = wide / n;
    return _Hall(slab, [
      for (var i = 0; i < n; i++)
        Rect.fromLTRB(
          side + span * i + 5,
          slab.bottom,
          side + span * (i + 1) - 5,
          base.top,
        ),
    ], base);
  }
}

class _HallPainter extends CustomPainter {
  _HallPainter(
    this.claim,
    this.reasons,
    this.ground,
    this.gone,
    this.last,
    this.t,
    this.grip,
    this.drag,
    this.tint,
  );
  final String claim;
  final List<Fields> reasons;
  final Fields ground;
  final int gone, last, grip;
  final double t, drag;
  final BookTint tint;

  double fallOf(int i) => i < 0
      ? 0
      : i < reasons.length
      ? reasons[i].number('weight')
      : ground.number('weight');

  @override
  void paint(Canvas canvas, Size size) {
    final plan = _Hall.plan(size, reasons.length);
    final slip = Curves.easeInCubic.transform((t / .38).clamp(0, 1));
    final land = Curves.bounceOut.transform(((t - .22) / .78).clamp(0, 1));
    final heal = Curves.easeOutBack.transform(t.clamp(0, 1));
    final amount = gone >= 0 ? fallOf(gone) * land : fallOf(last) * (1 - heal);
    final pivot = gone >= 0 ? gone : last;
    final all = pivot == reasons.length;
    final lean = pivot < 0 || all
        ? 0.0
        : (pivot - (reasons.length - 1) / 2) * .075 * amount +
              (amount > .5 ? .05 * amount : 0);
    final drop = (plan.columns.first.height - 34) * math.pow(amount, 1.4);

    canvas.drawRect(
      Rect.fromLTWH(0, plan.slab.bottom - 30, size.width, plan.ground.top),
      Paint()
        ..shader =
            RadialGradient(
              colors: [
                tint.glow.withValues(alpha: .3 * (1 - amount * .8)),
                tint.glow.withValues(alpha: 0),
              ],
            ).createShader(
              Rect.fromCenter(
                center: Offset(size.width / 2, size.height * .5),
                width: size.width * 1.2,
                height: size.height * .75,
              ),
            ),
    );

    final sink = all ? amount * 46 : 0.0;
    _stone(
      canvas,
      plan.ground.shift(Offset(0, sink)),
      const Color(0xff7d7466),
      const Color(0xff3a3530),
      1 - (all ? amount * .75 : 0),
      cracks: all ? amount : 0,
    );
    drawWords(
      canvas,
      ground.text('text'),
      plan.ground.center + Offset(0, sink - 8),
      type(16, weight: FontWeight.w600, color: const Color(0xfffaf4ea)),
      width: plan.ground.width - 24,
    );
    drawWords(
      canvas,
      'What it takes for granted',
      plan.ground.center + Offset(0, sink + 14),
      type(13, color: const Color(0xccf3e9da)),
    );

    for (final (i, r) in plan.columns.indexed) {
      canvas.save();
      var alpha = 1.0;
      if (i == gone) {
        canvas.translate(0, slip * (size.height - r.top));
        alpha = 1 - slip;
      } else if (i == last && gone < 0) {
        canvas.translate(0, (1 - heal) * 120);
        alpha = t.clamp(0, 1);
      } else if (i == grip) {
        canvas.translate(math.sin(drag * .5) * 2.5, drag * .35);
      } else if (amount > .4) {
        final side = i < pivot ? -1 : 1;
        final foot = Offset(r.center.dx, r.bottom);
        canvas.translate(foot.dx, foot.dy + sink);
        canvas.rotate(side * (.5 + .22 * (i - pivot).abs()) * amount);
        canvas.translate(-foot.dx, -foot.dy);
        alpha = 1 - amount * .3;
      } else {
        canvas.translate(0, sink);
      }
      _column(canvas, r, reasons[i].text('text'), alpha);
      canvas.restore();
    }

    canvas.save();
    final c = plan.slab.center;
    canvas.translate(c.dx, c.dy + drop + sink);
    canvas.rotate(lean);
    canvas.translate(-c.dx, -c.dy);
    canvas.drawRect(
      plan.slab.shift(const Offset(0, 14)),
      glowPaint(Colors.black, 16, .5),
    );
    _stone(
      canvas,
      plan.slab,
      Color.lerp(const Color(0xfff2e2c4), const Color(0xff8a7f72), amount)!,
      Color.lerp(const Color(0xffb7996b), const Color(0xff4a423b), amount)!,
      1,
      cracks: amount,
    );
    drawWords(
      canvas,
      claim,
      c,
      type(
        22,
        book: true,
        weight: FontWeight.w600,
        color: inkBrown,
        height: 1.14,
        optical: true,
      ),
      width: plan.slab.width - 40,
    );
    canvas.restore();

    if (amount > .3 && gone >= 0) {
      final dust = ((t - .3) / .7).clamp(0.0, 1.0);
      for (var i = 0; i < 26; i++) {
        final x = size.width * ((i * 37 % 100) / 100);
        final p = Offset(
          x + math.sin(i * 1.3) * 26 * dust,
          plan.ground.top - 6 - dust * (30 + i * 13 % 70) + dust * dust * 40,
        );
        canvas.drawCircle(
          p,
          2 + i % 4 * 1.7,
          glowPaint(
            const Color(0xffd9c9ac),
            3,
            .5 * math.sin(dust * math.pi) * amount,
          ),
        );
      }
    }
  }

  void _column(Canvas canvas, Rect r, String words, double alpha) {
    final shaft = r.deflate(4);
    final paint = Paint()
      ..shader = LinearGradient(
        colors: [
          const Color(0xff6b5a44).withValues(alpha: alpha),
          const Color(0xffe6d3b0).withValues(alpha: alpha),
          const Color(0xffcdb58c).withValues(alpha: alpha),
          const Color(0xff54452f).withValues(alpha: alpha),
        ],
        stops: const [0, .32, .6, 1],
      ).createShader(shaft);
    canvas.drawRect(shaft, paint);
    for (var k = 1; k < 6; k++) {
      final x = shaft.left + shaft.width * k / 6;
      canvas.drawLine(
        Offset(x, shaft.top + 16),
        Offset(x, shaft.bottom - 16),
        Paint()
          ..strokeWidth = 1.2
          ..color = const Color(0xff4a3a24).withValues(alpha: .2 * alpha),
      );
    }
    for (final cap in [
      Rect.fromLTWH(r.left - 1, r.top, r.width + 2, 15),
      Rect.fromLTWH(r.left - 1, r.bottom - 15, r.width + 2, 15),
    ]) {
      _stone(
        canvas,
        cap,
        const Color(0xffe9d8b8),
        const Color(0xff9c8258),
        alpha,
        radius: 4,
      );
    }
    canvas.save();
    canvas.translate(r.center.dx, r.center.dy);
    canvas.rotate(-math.pi / 2);
    drawWords(
      canvas,
      words,
      Offset.zero,
      type(
        17,
        weight: FontWeight.w700,
        color: inkBrown.withValues(alpha: alpha),
        height: 1.12,
        tracking: -.2,
      ),
      width: r.height - 50,
    );
    canvas.restore();
  }

  void _stone(
    Canvas canvas,
    Rect r,
    Color top,
    Color low,
    double alpha, {
    double cracks = 0,
    double radius = 9,
  }) {
    final shape = RRect.fromRectAndRadius(r, Radius.circular(radius));
    canvas.drawRRect(
      shape,
      Paint()
        ..shader = LinearGradient(
          begin: Alignment.topCenter,
          end: Alignment.bottomCenter,
          colors: [
            top.withValues(alpha: alpha),
            low.withValues(alpha: alpha),
          ],
        ).createShader(r),
    );
    canvas.drawRRect(
      shape.deflate(1),
      Paint()
        ..style = PaintingStyle.stroke
        ..color = Colors.white.withValues(alpha: .28 * alpha),
    );
    if (cracks < .5) return;
    final path = Path()..moveTo(r.left + r.width * .66, r.top);
    for (var k = 1; k <= 6; k++) {
      path.lineTo(
        r.left + r.width * (.66 + math.sin(k * 2.1) * .03 + k * .012),
        r.top + r.height * k / 6,
      );
    }
    canvas.drawPath(
      path,
      Paint()
        ..style = PaintingStyle.stroke
        ..strokeWidth = 2
        ..color = const Color(
          0xff1d1610,
        ).withValues(alpha: (cracks - .5) * 1.6),
    );
  }

  @override
  bool shouldRepaint(_HallPainter old) => true;
}
