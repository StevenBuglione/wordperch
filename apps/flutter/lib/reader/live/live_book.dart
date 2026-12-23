import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

import '../../ui/cover_tint.dart';
import 'motion.dart';

class LiveBook extends StatelessWidget {
  const LiveBook(
    this.motion, {
    required this.tint,
    required this.height,
    required this.presence,
    this.cover,
    super.key,
  });
  final LiveMotion motion;
  final CoverTint tint;
  final ImageProvider? cover;
  final double height, presence;

  static const ratio = .69;

  @override
  Widget build(BuildContext context) {
    final width = height * ratio;
    final radius = BorderRadius.horizontal(
      left: Radius.circular(height * .012),
      right: Radius.circular(height * .024),
    );
    final front = RepaintBoundary(
      child: ClipRRect(
        borderRadius: radius,
        child: Stack(
          fit: StackFit.expand,
          children: [
            if (cover case final image?)
              Image(
                image: image,
                fit: BoxFit.cover,
                gaplessPlayback: true,
                excludeFromSemantics: true,
              )
            else
              _Cloth(tint),
            const _Hinge(),
          ],
        ),
      ),
    );
    return SizedBox(
      width: width,
      height: height,
      child: AnimatedBuilder(
        animation: motion,
        child: front,
        builder: (context, front) {
          final angle = motion.open.clamp(0.0, 1.0) * 1.12;
          return Stack(
            clipBehavior: Clip.none,
            fit: StackFit.expand,
            children: [
              CustomPaint(painter: _AuraPainter(motion, tint, presence)),
              Opacity(
                opacity: motion.ink.clamp(0.0, 1.0),
                child: Stack(
                  clipBehavior: Clip.none,
                  fit: StackFit.expand,
                  children: [
                    CustomPaint(painter: _PagesPainter(motion, tint)),
                    Transform(
                      alignment: Alignment.centerLeft,
                      transform: Matrix4.identity()
                        ..setEntry(3, 2, -.42 / math.max(width, 1) * .62)
                        ..rotateY(-angle),
                      child: Stack(
                        fit: StackFit.expand,
                        children: [
                          front!,
                          if (angle > .02)
                            DecoratedBox(
                              decoration: BoxDecoration(
                                borderRadius: radius,
                                gradient: LinearGradient(
                                  colors: [
                                    Colors.black.withValues(alpha: 0),
                                    Colors.black.withValues(alpha: angle * .34),
                                  ],
                                ),
                              ),
                            ),
                        ],
                      ),
                    ),
                  ],
                ),
              ),
              IgnorePointer(
                child: CustomPaint(painter: _SpillPainter(motion, tint)),
              ),
            ],
          );
        },
      ),
    );
  }
}

class _Cloth extends StatelessWidget {
  const _Cloth(this.tint);
  final CoverTint tint;

  @override
  Widget build(BuildContext context) {
    Color deep(Color color, double light) =>
        HSLColor.fromColor(color).withLightness(light).toColor();
    return DecoratedBox(
      decoration: BoxDecoration(
        gradient: LinearGradient(
          begin: Alignment.topLeft,
          end: Alignment.bottomRight,
          colors: [deep(tint.start, .36), deep(tint.end, .24)],
        ),
      ),
    );
  }
}

class _Hinge extends StatelessWidget {
  const _Hinge();

  @override
  Widget build(BuildContext context) => const DecoratedBox(
    decoration: BoxDecoration(
      gradient: LinearGradient(
        colors: [
          Color(0x33ffffff),
          Color(0x00ffffff),
          Color(0x40000000),
          Color(0x14ffffff),
          Color(0x00ffffff),
        ],
        stops: [0, .018, .042, .066, .12],
      ),
    ),
  );
}

class _AuraPainter extends CustomPainter {
  _AuraPainter(this.motion, this.tint, this.presence) : super(repaint: motion);
  final LiveMotion motion;
  final CoverTint tint;
  final double presence;

  @override
  void paint(Canvas canvas, Size size) {
    if (presence <= 0) return;
    final book = Offset.zero & size;
    final dark = !tint.light;
    final lit = motion.light * (1 + motion.breath) * presence;
    final voice = motion.level;
    void pool(Offset at, double reach, Color color, double strength) {
      if (strength <= .003) return;
      canvas.drawCircle(
        at,
        reach,
        Paint()
          ..blendMode = dark ? BlendMode.plus : BlendMode.srcOver
          ..shader = ui.Gradient.radial(
            at,
            reach,
            [
              color.withValues(alpha: strength.clamp(0.0, 1.0)),
              color.withValues(alpha: (strength * .46).clamp(0.0, 1.0)),
              color.withValues(alpha: (strength * .12).clamp(0.0, 1.0)),
              color.withValues(alpha: 0),
            ],
            const [0, .36, .72, 1],
          ),
      );
    }

    final reach = size.height * (.92 + voice * .24);
    final power = (dark ? .40 : .44) * lit * (.7 + voice * .6);
    pool(
      book.center.translate(size.width * .34, -size.height * .06),
      reach,
      tint.end,
      power,
    );
    pool(
      book.center.translate(-size.width * .3, size.height * .1),
      reach * .92,
      tint.start,
      power * .92,
    );

    if (motion.waves > .02 && !motion.outward) {
      final swell = motion.still ? .35 : voice;
      final near = book.inflate(size.height * (.012 + swell * .05));
      canvas.drawRRect(
        RRect.fromRectAndRadius(near, Radius.circular(size.height * .06)),
        Paint()
          ..color = Color.lerp(tint.end, Colors.white, dark ? .35 : 0)!
              .withValues(
                alpha: ((.16 + swell * .62) * motion.waves * presence).clamp(
                  0.0,
                  1.0,
                ),
              )
          ..maskFilter = MaskFilter.blur(
            BlurStyle.normal,
            size.height * (.03 + swell * .035),
          ),
      );
    }

    if (motion.orbit > .02) {
      final turn = motion.still ? .8 : motion.time * 2.5;
      final ring = book.inflate(size.height * .034);
      for (final (wide, alpha) in [(size.height * .09, .26), (3.0, 1.0)]) {
        canvas.drawRRect(
          RRect.fromRectAndRadius(ring, Radius.circular(size.height * .05)),
          Paint()
            ..style = PaintingStyle.stroke
            ..strokeWidth = wide
            ..blendMode = dark ? BlendMode.plus : BlendMode.srcOver
            ..shader = ui.Gradient.sweep(
              ring.center,
              [
                tint.start.withValues(alpha: 0),
                Color.lerp(
                  tint.end,
                  Colors.white,
                  dark ? .4 : 0,
                )!.withValues(alpha: alpha * motion.orbit * presence),
                tint.start.withValues(alpha: 0),
                tint.start.withValues(alpha: 0),
              ],
              const [0, .34, .42, 1],
              TileMode.clamp,
              0,
              math.pi * 2,
              (Matrix4.identity()
                    ..translateByDouble(ring.center.dx, ring.center.dy, 0, 1)
                    ..rotateZ(turn)
                    ..translateByDouble(-ring.center.dx, -ring.center.dy, 0, 1))
                  .storage,
            ),
        );
      }
    }

    canvas.drawRRect(
      RRect.fromRectAndRadius(
        book.translate(0, size.height * .035).deflate(2),
        const Radius.circular(6),
      ),
      Paint()
        ..color = Colors.black.withValues(alpha: (dark ? .55 : .28) * presence)
        ..maskFilter = MaskFilter.blur(BlurStyle.normal, size.height * .05),
    );
  }

  @override
  bool shouldRepaint(_AuraPainter old) =>
      old.presence != presence || old.tint != tint || old.motion != motion;
}

class _PagesPainter extends CustomPainter {
  _PagesPainter(this.motion, this.tint) : super(repaint: motion);
  final LiveMotion motion;
  final CoverTint tint;

  @override
  void paint(Canvas canvas, Size size) {
    final h = size.height, w = size.width;
    final back = RRect.fromRectAndCorners(
      Offset.zero & size,
      topRight: Radius.circular(h * .024),
      bottomRight: Radius.circular(h * .024),
    );
    final deep = HSLColor.fromColor(tint.start).withLightness(.16).toColor();
    canvas.drawRRect(back, Paint()..color = deep);
    final sheet = Rect.fromLTRB(w * .03, h * .014, w * .975, h * .986);
    final glow = (motion.light * (.72 + motion.level * .5)).clamp(0.0, 1.0);
    final paper = Color.lerp(
      const Color(0xffb9b0a0),
      const Color(0xfffffaf0),
      glow,
    )!;
    final warm = Color.lerp(paper, tint.end, .30)!;
    canvas.drawRRect(
      RRect.fromRectAndRadius(sheet, Radius.circular(h * .012)),
      Paint()
        ..shader = ui.Gradient.linear(
          sheet.centerLeft,
          sheet.centerRight,
          [Color.lerp(warm, deep, .5)!, warm, paper, paper],
          const [0, .16, .5, 1],
        ),
    );
    final line = Paint()
      ..strokeWidth = h * .008
      ..strokeCap = StrokeCap.round
      ..color = deep.withValues(alpha: .26);
    for (var i = 0; i < 15; i++) {
      final y = h * (.12 + i * .053);
      final short = i % 5 == 4 ? .52 : .87 - (i * 37 % 11) * .004;
      canvas.drawLine(Offset(w * .15, y), Offset(w * short, y), line);
    }
    final edge = Paint()
      ..strokeWidth = .7
      ..color = deep.withValues(alpha: .3);
    for (var i = 0; i < 3; i++) {
      final x = sheet.right - 1.2 - i * 1.5;
      canvas.drawLine(Offset(x, h * .02), Offset(x, h * .98), edge);
    }
  }

  @override
  bool shouldRepaint(_PagesPainter old) =>
      old.tint != tint || old.motion != motion;
}

class _SpillPainter extends CustomPainter {
  _SpillPainter(this.motion, this.tint) : super(repaint: motion);
  final LiveMotion motion;
  final CoverTint tint;

  @override
  void paint(Canvas canvas, Size size) {
    final open = motion.open.clamp(0.0, 1.0);
    final strength = open * motion.light * (.34 + motion.level * .55);
    if (strength < .02) return;
    final bright = Color.lerp(tint.end, Colors.white, .55)!;
    final at = Offset(size.width * (1 - open * .26), size.height * .5);
    final wide = size.width * (.62 + motion.level * .26);
    canvas
      ..save()
      ..translate(at.dx, at.dy)
      ..scale(1, 1.55)
      ..drawCircle(
        Offset.zero,
        wide,
        Paint()
          ..blendMode = tint.light ? BlendMode.softLight : BlendMode.plus
          ..shader = ui.Gradient.radial(
            Offset.zero,
            wide,
            [
              bright.withValues(alpha: (strength * .62).clamp(0.0, 1.0)),
              tint.end.withValues(alpha: (strength * .26).clamp(0.0, 1.0)),
              tint.end.withValues(alpha: 0),
            ],
            const [0, .42, 1],
          ),
      )
      ..restore();
  }

  @override
  bool shouldRepaint(_SpillPainter old) =>
      old.tint != tint || old.motion != motion;
}
