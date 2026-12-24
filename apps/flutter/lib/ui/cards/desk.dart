import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../haptics.dart';
import '../motion.dart';
import '../typography.dart';
import 'mind_kit.dart';
import 'models.dart';
import 'shell.dart';

class ThinkingDesk extends StatefulWidget {
  const ThinkingDesk({
    required this.cards,
    required this.groups,
    required this.mode,
    required this.missing,
    required this.moved,
    super.key,
  });
  final List<Fields> cards, groups;
  final String mode;
  final Fields missing;
  final VoidCallback moved;
  @override
  State<ThinkingDesk> createState() => _ThinkingDeskState();
}

class _ThinkingDeskState extends State<ThinkingDesk> {
  final spots = <int, Offset>{};
  final order = <int>[];
  int? held;
  Size size = Size.zero;
  static const card = Size(116, 78);

  bool get outline => widget.mode == 'outline';

  Offset scattered(int i) {
    final columns = 3;
    final x = (i % columns + .5) / columns * size.width;
    final y = (i ~/ columns + .5) / 3.1 * size.height;
    return Offset(x + math.sin(i * 2.3) * 13, y + math.cos(i * 1.7) * 18 + 6);
  }

  Offset pool(int g) => [
    Offset(size.width * .29, size.height * .25),
    Offset(size.width * .71, size.height * .5),
    Offset(size.width * .3, size.height * .77),
  ][g % 3];

  Offset sorted(int i) {
    final group = widget.cards[i].whole('group');
    final mates = [
      for (var k = 0; k < widget.cards.length; k++)
        if (widget.cards[k].whole('group') == group) k,
    ];
    final n = mates.indexOf(i);
    final row = n ~/ 3;
    return pool(group) +
        const [Offset(-50, -28), Offset(54, -16), Offset(-4, 50)][n % 3] +
        Offset(row * 14, row * 20);
  }

  void arrange() {
    for (var i = 0; i < widget.cards.length; i++) {
      spots[i] = widget.mode == 'loose' ? scattered(i) : sorted(i);
    }
  }

  @override
  void didUpdateWidget(ThinkingDesk old) {
    super.didUpdateWidget(old);
    if (old.mode != widget.mode && widget.mode != 'loose') arrange();
  }

  int? groupAt(Offset at) {
    for (var g = 0; g < widget.groups.length; g++) {
      if ((at - pool(g)).distance < 108) return g;
    }
    return null;
  }

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) {
      if (size != box.biggest) {
        size = box.biggest;
        arrange();
      }
      if (order.length != widget.cards.length) {
        order
          ..clear()
          ..addAll(List.generate(widget.cards.length, (i) => i));
      }
      return Stack(
        clipBehavior: Clip.none,
        children: [
          Positioned.fill(
            child: Follow(
              outline ? 0 : 1,
              (context, shown) => Ambient(
                seconds: 9,
                builder: (context, turn, _) => CustomPaint(
                  painter: _Pools(
                    [
                      for (var g = 0; g < widget.groups.length; g++)
                        (
                          pool(g),
                          spots.values.where((s) => groupAt(s) == g).length,
                          Color(widget.groups[g].whole('color')),
                        ),
                    ],
                    turn,
                    shown,
                  ),
                ),
              ),
            ),
          ),
          for (final (g, group) in widget.groups.indexed) _label(g, group),
          for (final i in order) _card(i),
          _gap(),
        ],
      );
    },
  );

  double rowTop(int group, int place) {
    var y = 10.0;
    for (var g = 0; g < group; g++) {
      y += 34.0 + widget.cards.where((c) => c.whole('group') == g).length * 38;
      if (g == widget.missing.whole('group')) y += 38;
    }
    return y + 34 + place * 38;
  }

  Widget _label(int g, Fields group) {
    final inside = [
      for (final MapEntry(:key, :value) in spots.entries)
        if (groupAt(value) == g) widget.cards[key].whole('group'),
    ];
    final right = inside.where((k) => k == g).length;
    final named = outline || widget.mode != 'loose' || right >= 2;
    final color = Color(group.whole('color'));
    return AnimatedPositioned(
      duration: motion(context, 700),
      curve: const Cubic(.16, 1, .3, 1),
      left: outline ? 24 : pool(g).dx - 90,
      top: outline ? rowTop(g, 0) - 30 : pool(g).dy - 118,
      width: outline ? size.width - 48 : 180,
      child: AnimatedOpacity(
        opacity: named ? 1 : 0,
        duration: motion(context, 500),
        child: Text(
          group.text('name'),
          textAlign: outline ? TextAlign.left : TextAlign.center,
          style: type(
            outline ? 19 : 16,
            weight: FontWeight.w700,
            color: Color.lerp(color, Colors.white, .5)!,
            tracking: -.2,
          ),
        ),
      ),
    );
  }

  Widget _card(int i) {
    final f = widget.cards[i];
    final at = spots[i]!;
    final own = f.text('kind') == 'note';
    final group = f.whole('group');
    final place = [
      for (var k = 0; k < i; k++)
        if (widget.cards[k].whole('group') == group) k,
    ].length;
    final up = held == i;
    return AnimatedPositioned(
      key: ValueKey(i),
      duration: up ? Duration.zero : motion(context, 720 + i * 30),
      curve: const Cubic(.2, 1.1, .3, 1),
      left: outline ? 24 : at.dx - card.width / 2,
      top: outline ? rowTop(group, place) : at.dy - card.height / 2,
      width: outline ? size.width - 48 : card.width,
      height: outline ? 34 : card.height,
      child: GestureDetector(
        onPanStart: outline
            ? null
            : (_) => setState(() {
                held = i;
                order
                  ..remove(i)
                  ..add(i);
                Haptics.press();
              }),
        onPanUpdate: outline
            ? null
            : (d) => setState(() {
                final next = spots[i]! + d.delta;
                spots[i] = Offset(
                  next.dx.clamp(50, size.width - 50),
                  next.dy.clamp(36, size.height - 36),
                );
              }),
        onPanEnd: outline
            ? null
            : (_) => setState(() {
                held = null;
                if (groupAt(spots[i]!) != null) Haptics.selection();
                widget.moved();
              }),
        child: AnimatedRotation(
          turns: up || outline ? 0 : math.sin(i * 1.9) * .012,
          duration: motion(context, 300),
          child: AnimatedScale(
            scale: up ? 1.09 : 1,
            duration: motion(context, 180),
            child: Paper(
              tone: own ? const Color(0xffdce7f7) : const Color(0xfffbeecb),
              radius: 11,
              lift: up ? 2.2 : 1,
              padding: const EdgeInsets.symmetric(horizontal: 11, vertical: 8),
              child: Align(
                alignment: Alignment.centerLeft,
                child: Text(
                  f.text('text'),
                  maxLines: outline ? 1 : 3,
                  overflow: TextOverflow.ellipsis,
                  style: type(
                    13.5,
                    book: true,
                    weight: FontWeight.w500,
                    color: inkBrown,
                    height: 1.2,
                  ),
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }

  Offset _room(int group) {
    const mine = Size(142, 90);
    final taken = [
      for (final spot in spots.values)
        Rect.fromCenter(center: spot, width: card.width, height: card.height),
      for (var g = 0; g < widget.groups.length; g++)
        Rect.fromCenter(
          center: pool(g) - const Offset(0, 107),
          width: 150,
          height: 26,
        ),
    ];
    var best = pool(group), least = double.infinity;
    for (var x = 79.0; x <= size.width - 79; x += 12) {
      for (var y = 52.0; y <= size.height - 52; y += 12) {
        final spot = Offset(x, y);
        final box = Rect.fromCenter(
          center: spot,
          width: mine.width,
          height: mine.height,
        ).inflate(5);
        var cost = (spot - pool(group)).distance;
        for (final other in taken) {
          final both = box.intersect(other);
          if (both.width > 0 && both.height > 0) {
            cost += 300 + both.width * both.height;
          }
        }
        if (cost < least) {
          least = cost;
          best = spot;
        }
      }
    }
    return best;
  }

  Widget _gap() {
    final g = widget.missing.whole('group');
    final shown = widget.mode == 'missing' || outline;
    final count = widget.cards.where((c) => c.whole('group') == g).length;
    final at = shown ? _room(g) : pool(g);
    return AnimatedPositioned(
      duration: motion(context, 760),
      curve: const Cubic(.16, 1, .3, 1),
      left: outline ? 24 : at.dx - 71,
      top: outline ? rowTop(g, count) : at.dy - 45,
      width: outline ? size.width - 48 : 142,
      height: outline ? 34 : 90,
      child: IgnorePointer(
        ignoring: !shown,
        child: AnimatedOpacity(
          opacity: shown ? 1 : 0,
          duration: motion(context, 600),
          child: Container(
            alignment: Alignment.centerLeft,
            padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
            decoration: BoxDecoration(
              borderRadius: BorderRadius.circular(11),
              color: const Color(0xe6251d33),
              border: Border.all(color: const Color(0xffd3b0ff), width: 1.4),
              boxShadow: const [
                BoxShadow(color: Color(0x66b48cff), blurRadius: 22),
              ],
            ),
            child: Text(
              widget.missing.text('text'),
              maxLines: outline ? 1 : 4,
              overflow: TextOverflow.ellipsis,
              style: type(
                13.5,
                weight: FontWeight.w600,
                color: const Color(0xffeadcff),
                height: 1.22,
              ),
            ),
          ),
        ),
      ),
    );
  }
}

class _Pools extends CustomPainter {
  _Pools(this.pools, this.turn, this.shown);
  final List<(Offset, int, Color)> pools;
  final double turn, shown;
  @override
  void paint(Canvas canvas, Size size) {
    for (final (g, (at, count, color)) in pools.indexed) {
      final breath = 1 + .025 * wave(turn, g * .3);
      final path = Path();
      for (var k = 0; k <= 60; k++) {
        final a = k / 60 * math.pi * 2;
        final r =
            100 * breath * (1 + .05 * math.sin(a * 3 + turn * math.pi * 2 + g));
        final p = at + Offset(math.cos(a) * r, math.sin(a) * r * .92);
        k == 0 ? path.moveTo(p.dx, p.dy) : path.lineTo(p.dx, p.dy);
      }
      final heat = (.10 + math.min(count, 3) * .07) * shown;
      canvas.drawPath(path, glowPaint(color, 18, heat));
      canvas.drawPath(
        path,
        Paint()
          ..style = PaintingStyle.stroke
          ..strokeWidth = 1.2
          ..color = color.withValues(alpha: (.16 + count * .08) * shown),
      );
    }
  }

  @override
  bool shouldRepaint(_Pools old) => true;
}
