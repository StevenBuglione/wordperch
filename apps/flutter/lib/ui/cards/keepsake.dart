import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../haptics.dart';
import '../motion.dart';
import '../typography.dart';
import 'mind_kit.dart';
import 'models.dart';
import 'shell.dart';

class KeepsakeShelf extends StatefulWidget {
  const KeepsakeShelf({
    required this.items,
    required this.at,
    required this.pick,
    super.key,
  });
  final List<Fields> items;
  final int at;
  final ValueChanged<int> pick;
  @override
  State<KeepsakeShelf> createState() => _KeepsakeShelfState();
}

class _KeepsakeShelfState extends State<KeepsakeShelf> {
  double yaw = 0, tilt = .62;

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) {
      final f = widget.items[widget.at.clamp(0, widget.items.length - 1)];
      return Column(
        children: [
          Expanded(
            child: GestureDetector(
              behavior: HitTestBehavior.opaque,
              onPanUpdate: (d) => setState(() {
                yaw += d.delta.dx * .012;
                tilt = (tilt - d.delta.dy * .006).clamp(.12, 1.35);
              }),
              onPanEnd: (_) => Haptics.select(),
              child: TweenAnimationBuilder<double>(
                key: ValueKey(widget.at),
                tween: Tween(begin: 0, end: 1),
                duration: motion(context, 2200),
                curve: Curves.easeOutCubic,
                builder: (context, grown, _) => Ambient(
                  seconds: 40,
                  builder: (context, turn, _) => CustomPaint(
                    size: Size.infinite,
                    painter: BloomPainter(
                      f,
                      yaw + turn * math.pi * 2,
                      tilt,
                      grown,
                    ),
                  ),
                ),
              ),
            ),
          ),
          Padding(
            padding: const EdgeInsets.symmetric(horizontal: 28),
            child: AnimatedSwitcher(
              duration: motion(context, 420),
              child: Column(
                key: ValueKey(widget.at),
                spacing: 6,
                children: [
                  Text(
                    f.text('title'),
                    textAlign: TextAlign.center,
                    style: type(
                      29,
                      book: true,
                      weight: FontWeight.w600,
                      optical: true,
                    ),
                  ),
                  Text(
                    f.text('text'),
                    textAlign: TextAlign.center,
                    style: type(
                      16,
                      color: const Color(0xffcfc9cd),
                      height: 1.4,
                    ),
                  ),
                ],
              ),
            ),
          ),
          const SizedBox(height: 20),
          SizedBox(
            height: 118,
            child: Stack(
              children: [
                Positioned(
                  left: 0,
                  right: 0,
                  bottom: 8,
                  child: Container(
                    height: 13,
                    decoration: const BoxDecoration(
                      gradient: LinearGradient(
                        begin: Alignment.topCenter,
                        end: Alignment.bottomCenter,
                        colors: [Color(0xffa87449), Color(0xff432817)],
                      ),
                      boxShadow: [
                        BoxShadow(
                          color: Color(0xaa000000),
                          blurRadius: 16,
                          offset: Offset(0, 9),
                        ),
                      ],
                    ),
                  ),
                ),
                Row(
                  children: [
                    for (final (i, item) in widget.items.indexed)
                      Expanded(
                        child: Semantics(
                          button: true,
                          label: item.text('title'),
                          child: GestureDetector(
                            behavior: HitTestBehavior.opaque,
                            onTap: () {
                              Haptics.press();
                              widget.pick(i);
                            },
                            child: AnimatedOpacity(
                              duration: motion(context, 300),
                              opacity: i == widget.at ? 1 : .6,
                              child: Padding(
                                padding: const EdgeInsets.only(bottom: 19),
                                child: CustomPaint(
                                  size: Size.infinite,
                                  painter: BloomPainter(
                                    item,
                                    .4,
                                    .75,
                                    1,
                                    small: true,
                                  ),
                                ),
                              ),
                            ),
                          ),
                        ),
                      ),
                  ],
                ),
              ],
            ),
          ),
        ],
      );
    },
  );
}

class BloomPainter extends CustomPainter {
  BloomPainter(this.f, this.yaw, this.tilt, this.grown, {this.small = false});
  final Fields f;
  final double yaw, tilt, grown;
  final bool small;

  Offset flat(double x, double y, double z, double s, Offset c) {
    final cy = math.cos(yaw), sy = math.sin(yaw);
    final x1 = x * cy - z * sy, z1 = x * sy + z * cy;
    final ct = math.cos(tilt), st = math.sin(tilt);
    final y1 = y * ct - z1 * st, z2 = y * st + z1 * ct;
    final p = 3.4 / (3.4 + z2);
    return c + Offset(x1 * p, y1 * p) * s;
  }

  double deep(double x, double y, double z) =>
      y * math.sin(tilt) +
      (x * math.sin(yaw) + z * math.cos(yaw)) * math.cos(tilt);

  @override
  void paint(Canvas canvas, Size size) {
    final petals = f.whole('petals', 13), seeds = f.whole('seeds', 20);
    final hue = f.number('hue'), hue2 = f.number('hue2');
    final kind = f.number('curl');
    final s = small ? size.height * .4 : math.min(size.width, size.height) * .4;
    final c = Offset(
      size.width / 2,
      small ? size.height * .52 : size.height * .5,
    );
    if (!small) {
      canvas.drawCircle(
        c,
        s * 1.1,
        glowPaint(HSLColor.fromAHSL(1, hue, .7, .5).toColor(), 70, .36),
      );
      canvas.drawOval(
        Rect.fromCenter(
          center: Offset(c.dx, size.height * .94),
          width: s * 1.5,
          height: 20,
        ),
        glowPaint(Colors.black, 13, .8),
      );
    }
    final shapes = <(double, Path, Color)>[];
    for (var i = 0; i < petals; i++) {
      final ring = i % 3;
      final a = i * 2.39996;
      final long =
          (.62 + .38 * ((math.sin(i * 1.7) + 1) / 2)) *
          (1 - ring * .17) *
          Curves.easeOutBack.transform(
            ((grown * 1.7) - i / petals * .7).clamp(0, 1),
          );
      if (long <= .02) continue;
      final wide = .2 + kind * .14;
      final left = <Offset>[], right = <Offset>[], spine = <Offset>[];
      for (var k = 0; k <= 10; k++) {
        final u = k / 10;
        final r = u * long * 1.08;
        final y =
            -(math.sin(u * math.pi * .72) * (.34 + ring * .27) -
                u * u * kind * .4);
        final w = math.sin(math.pow(u, .75) * math.pi) * wide * long;
        final x = math.cos(a) * r, z = math.sin(a) * r;
        final nx = -math.sin(a) * w, nz = math.cos(a) * w;
        left.add(flat(x + nx, y, z + nz, s, c));
        right.add(flat(x - nx, y, z - nz, s, c));
        spine.add(flat(x, y + .035, z, s, c));
      }
      for (final (edge, shade) in [(left, .0), (right, -.13)]) {
        final path = Path()..addPolygon([...edge, ...spine.reversed], true);
        final light = .5 + .15 * math.cos(a + yaw) + ring * .06 + shade;
        shapes.add((
          deep(
            math.cos(a) * long * .6,
            -.2 - ring * .1,
            math.sin(a) * long * .6,
          ),
          path,
          HSLColor.fromAHSL(
            .95,
            (hue + (hue2 - hue) * (i / petals)) % 360,
            .62,
            light.clamp(.2, .82),
          ).toColor(),
        ));
      }
    }
    shapes.sort((a, b) => b.$1.compareTo(a.$1));
    for (final (_, path, color) in shapes) {
      canvas.drawPath(path, Paint()..color = color);
      canvas.drawPath(
        path,
        Paint()
          ..style = PaintingStyle.stroke
          ..strokeWidth = small ? .4 : .9
          ..color = Colors.white.withValues(alpha: .26),
      );
    }
    for (var i = 0; i < seeds; i++) {
      final a = i * 2.39996, r = math.sqrt(i / seeds) * .23;
      final show = ((grown - .55) * 3 - i / seeds * .4).clamp(0.0, 1.0);
      final p = flat(
        math.cos(a) * r,
        -.3 - (.055 - r * r) * 2.4,
        math.sin(a) * r,
        s,
        c,
      );
      if (!small) {
        canvas.drawCircle(
          p,
          8,
          glowPaint(const Color(0xffffcf5a), 5, .4 * show),
        );
      }
      canvas.drawCircle(
        p,
        (small ? 1.3 : 3.8) * show,
        Paint()..color = const Color(0xffffe092),
      );
    }
  }

  @override
  bool shouldRepaint(BloomPainter old) =>
      old.yaw != yaw || old.tilt != tilt || old.grown != grown || old.f != f;
}
