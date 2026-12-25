import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/test_me/book_look.dart';

class LivingGround extends StatefulWidget {
  const LivingGround(this.look, {this.dim = 0, super.key});
  final BookLook look;
  final double dim;
  @override
  State<LivingGround> createState() => _LivingGroundState();
}

class _LivingGroundState extends State<LivingGround>
    with SingleTickerProviderStateMixin {
  late final turn = AnimationController(
    vsync: this,
    duration: const Duration(seconds: 70),
  );

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (MediaQuery.disableAnimationsOf(context)) {
      turn.stop();
    } else if (!turn.isAnimating) {
      turn.repeat();
    }
  }

  @override
  void dispose() {
    turn.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => RepaintBoundary(
    child: CustomPaint(
      size: Size.infinite,
      painter: _Living(
        widget.look,
        turn,
        dark: Tones.of(context) != Tones.paper,
        dim: widget.dim,
      ),
    ),
  );
}

class _Living extends CustomPainter {
  _Living(this.look, this.turn, {required this.dark, required this.dim})
    : super(repaint: turn);
  final BookLook look;
  final Animation<double> turn;
  final bool dark;
  final double dim;

  static const _rich = [
    ...[1.88, -.89, -.09, .0, .0],
    ...[-.27, 1.26, -.09, .0, .0],
    ...[-.27, -.89, 2.06, .0, .0],
    ...[.0, .0, .0, 1.0, .0],
  ];
  static final _bright = [
    for (final (i, by) in _rich.indexed) i < 15 ? by * 1.42 : by,
  ];

  @override
  void paint(Canvas canvas, Size size) {
    final whole = Offset.zero & size;
    canvas.drawRect(whole, Paint()..color = look.ground(dark: dark));
    final angle = turn.value * math.pi * 2;
    final from = Rect.fromLTWH(
      0,
      0,
      look.aura.width.toDouble(),
      look.aura.height.toDouble(),
    );
    void light(Offset at, double wide, double turned, double alpha) {
      canvas
        ..save()
        ..translate(at.dx * size.width, at.dy * size.height)
        ..rotate(turned);
      canvas.drawImageRect(
        look.aura,
        from,
        Rect.fromCenter(center: Offset.zero, width: wide, height: wide),
        Paint()
          ..color = Color.fromRGBO(0, 0, 0, alpha)
          ..filterQuality = FilterQuality.medium
          ..colorFilter = ColorFilter.matrix(dark ? _bright : _rich),
      );
      canvas.restore();
    }

    canvas.clipRect(whole);
    double wave(double pace, double from) => math.sin(angle * pace + from);
    light(
      Offset(.28 + .16 * wave(2, 0), .2 + .08 * wave(3, 1)),
      size.height * 1.15,
      angle,
      dark ? .95 : .6,
    );
    light(
      Offset(.86 + .14 * wave(3, 2), .56 + .1 * wave(2, .4)),
      size.height * 1.05,
      2.2 - angle * 2,
      dark ? .9 : .55,
    );
    light(
      Offset(.2 + .18 * wave(2, 4), .92 + .06 * wave(3, 3)),
      size.height * .95,
      4 + angle * 2,
      dark ? .85 : .5,
    );
    final ground = look.ground(dark: dark);
    canvas.drawRect(
      whole,
      Paint()
        ..shader = ui.Gradient.linear(
          Offset.zero,
          Offset(0, size.height),
          [
            ground.withValues(alpha: dark ? .34 + dim : .4),
            ground.withValues(alpha: dark ? .26 + dim * .5 : .4),
            ground.withValues(alpha: dark ? .44 + dim : .4),
          ],
          const [0, .5, 1],
        ),
    );
  }

  @override
  bool shouldRepaint(_Living old) => old.look != look || old.dark != dark;
}
