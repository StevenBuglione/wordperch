import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

import '../tones.dart';
import 'light.dart';

class LivingGround extends StatefulWidget {
  const LivingGround(this.aura, {this.hue, super.key});
  final CoverAura? aura;
  final HSLColor? hue;
  @override
  State<LivingGround> createState() => _LivingGroundState();
}

class _LivingGroundState extends State<LivingGround>
    with TickerProviderStateMixin {
  late final turn = AnimationController(
    vsync: this,
    duration: const Duration(seconds: 70),
  );
  late final rise = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 700),
    value: widget.aura == null ? 0 : 1,
  );
  bool still = false;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    still = MediaQuery.disableAnimationsOf(context);
    if (still) {
      turn.stop();
    } else if (!turn.isAnimating) {
      turn.repeat();
    }
  }

  @override
  void didUpdateWidget(LivingGround old) {
    super.didUpdateWidget(old);
    if (old.aura != null || widget.aura == null) return;
    if (still) {
      rise.value = 1;
    } else {
      rise.forward();
    }
  }

  @override
  void dispose() {
    turn.dispose();
    rise.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    if (tones == Tones.contrast) return ColoredBox(color: tones.canvas);
    return RepaintBoundary(
      child: CustomPaint(
        size: Size.infinite,
        painter: _Living(
          widget.aura?.picture,
          CoverAura.ground(
            widget.aura?.hue ?? widget.hue ?? CoverAura.plain,
            dark: tones.isDark,
          ),
          turn,
          rise,
          dark: tones.isDark,
        ),
      ),
    );
  }
}

class _Living extends CustomPainter {
  _Living(this.aura, this.ground, this.turn, this.rise, {required this.dark})
    : super(repaint: Listenable.merge([turn, rise]));
  final ui.Image? aura;
  final Color ground;
  final Animation<double> turn, rise;
  final bool dark;

  static const _rich = [
    ...[1.88, -.89, -.09, .0, .0],
    ...[-.27, 1.26, -.09, .0, .0],
    ...[-.27, -.89, 2.06, .0, .0],
    ...[.0, .0, .0, 1.0, .0],
  ];
  static final _bright = [
    for (final (i, by) in _rich.indexed) i < 15 ? by * 1.42 : by,
  ];

  static final _lifted = [
    for (final (i, by) in _rich.indexed)
      i >= 15
          ? by
          : i % 5 == 4
          ? 112.0
          : by * .95,
  ];

  @override
  void paint(Canvas canvas, Size size) {
    final whole = Offset.zero & size;
    canvas.drawRect(whole, Paint()..color = ground);
    final aura = this.aura;
    if (aura == null || size.isEmpty) return;
    final angle = turn.value * math.pi * 2;
    final from = Rect.fromLTWH(
      0,
      0,
      aura.width.toDouble(),
      aura.height.toDouble(),
    );
    final long = size.longestSide;
    void light(Offset at, double wide, double turned, double alpha) {
      canvas
        ..save()
        ..translate(at.dx * size.width, at.dy * size.height)
        ..rotate(turned)
        ..drawImageRect(
          aura,
          from,
          Rect.fromCenter(
            center: Offset.zero,
            width: wide * long,
            height: wide * long,
          ),
          Paint()
            ..color = Color.fromRGBO(0, 0, 0, alpha * rise.value)
            ..filterQuality = FilterQuality.medium
            ..colorFilter = ColorFilter.matrix(dark ? _bright : _lifted),
        )
        ..restore();
    }

    double wave(double pace, double from) => math.sin(angle * pace + from);
    canvas
      ..save()
      ..clipRect(whole);
    light(
      Offset(.28 + .16 * wave(2, 0), .2 + .08 * wave(3, 1)),
      1.15,
      angle,
      dark ? .95 : .7,
    );
    light(
      Offset(.86 + .14 * wave(3, 2), .56 + .1 * wave(2, .4)),
      1.05,
      2.2 - angle * 2,
      dark ? .9 : .65,
    );
    light(
      Offset(.2 + .18 * wave(2, 4), .92 + .06 * wave(3, 3)),
      .95,
      4 + angle * 2,
      dark ? .85 : .6,
    );
    canvas
      ..drawRect(
        whole,
        Paint()
          ..shader = ui.Gradient.linear(
            Offset.zero,
            Offset(0, size.height),
            [
              ground.withValues(alpha: dark ? .34 : .3),
              ground.withValues(alpha: dark ? .26 : .3),
              ground.withValues(alpha: dark ? .44 : .3),
            ],
            const [0, .5, 1],
          ),
      )
      ..restore();
  }

  @override
  bool shouldRepaint(_Living old) =>
      old.aura != aura || old.dark != dark || old.ground != ground;
}
