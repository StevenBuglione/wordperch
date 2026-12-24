import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../haptics.dart';
import '../motion.dart';
import '../typography.dart';
import 'models.dart';
import 'shell.dart';

const _lift = [
  Shadow(color: Color(0xff1a161a), blurRadius: 5),
  Shadow(color: Color(0xff1a161a), blurRadius: 2),
];

class Constellation extends StatefulWidget {
  const Constellation({
    required this.people,
    required this.bonds,
    required this.chapter,
    required this.focus,
    required this.choose,
    this.title = 'Who’s connected',
    super.key,
  });
  final List<Person> people;
  final List<Bond> bonds;
  final int chapter;
  final String? focus;
  final ValueChanged<String?> choose;
  final String title;

  @override
  State<Constellation> createState() => _ConstellationState();
}

class _ConstellationState extends State<Constellation>
    with SingleTickerProviderStateMixin {
  static const height = 366.0;
  late final move = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 900),
    value: 1,
  );
  Map<String, Offset> from = {}, to = {};
  double width = 0;

  List<Person> get visible =>
      widget.people.where((p) => p.since <= widget.chapter).toList();
  List<Bond> get ties => widget.bonds
      .where((b) => b.since <= widget.chapter)
      .toList(growable: false);

  String? get focus =>
      visible.any((p) => p.id == widget.focus) ? widget.focus : null;

  Set<String> get near => {
    for (final b in ties)
      if (focus != null && b.touches(focus!)) b.other(focus!),
  };

  @override
  void didUpdateWidget(Constellation old) {
    super.didUpdateWidget(old);
    if (old.chapter != widget.chapter ||
        old.focus != widget.focus ||
        old.people.length != widget.people.length) {
      settle(animate: true);
    }
  }

  @override
  void dispose() {
    move.dispose();
    super.dispose();
  }

  Map<String, Offset> get now {
    final t = const Cubic(.2, 1.15, .32, 1).transform(move.value);
    return {
      for (final e in to.entries)
        e.key: Offset.lerp(from[e.key] ?? e.value, e.value, t)!,
    };
  }

  void settle({required bool animate}) {
    if (width == 0) return;
    final start = now;
    final people = visible;
    final centre = Offset(width / 2, height / 2 - 14);
    final place = <String, Offset>{
      for (final (i, p) in people.indexed)
        p.id:
            start[p.id] ??
            centre +
                Offset.fromDirection(
                  i / people.length * math.pi * 2 - math.pi / 2,
                  width * .32,
                ),
    };
    final target = focus;
    final close = near;
    if (target != null) {
      final ring = close.toList()
        ..sort(
          (a, b) => (place[a]! - centre).direction.compareTo(
            (place[b]! - centre).direction,
          ),
        );
      final first = ring.isEmpty
          ? 0.0
          : (place[ring.first]! - centre).direction;
      place[target] = centre;
      for (final (i, id) in ring.indexed) {
        final angle = first + i / ring.length * math.pi * 2;
        place[id] =
            centre +
            Offset(math.cos(angle) * width * .335, math.sin(angle) * 124);
      }
      final rest = [
        for (final p in people)
          if (p.id != target && !close.contains(p.id)) p.id,
      ];
      for (final (i, id) in rest.indexed) {
        place[id] = Offset(width * (i + 1) / (rest.length + 1), height - 12);
      }
    } else {
      final bonds = ties;
      for (var step = 0; step < 220; step++) {
        final heat = 1 - step / 220;
        final push = {for (final p in people) p.id: Offset.zero};
        for (var i = 0; i < people.length; i++) {
          for (var j = i + 1; j < people.length; j++) {
            final a = people[i].id, b = people[j].id;
            var gap = place[a]! - place[b]!;
            if (gap.distance < 1) gap = Offset(1, i - j + .5);
            final force = gap / gap.distance * (5200 / gap.distanceSquared) * 6;
            push[a] = push[a]! + force;
            push[b] = push[b]! - force;
          }
        }
        for (final bond in bonds) {
          final a = place[bond.from], b = place[bond.to];
          if (a == null || b == null) continue;
          final gap = b - a;
          final pull =
              gap / math.max(gap.distance, 1) * (gap.distance - 104) * .055;
          push[bond.from] = push[bond.from]! + pull;
          push[bond.to] = push[bond.to]! - pull;
        }
        for (final p in people) {
          var next =
              place[p.id]! +
              (push[p.id]! + (centre - place[p.id]!) * .035) * heat;
          next = Offset(
            next.dx.clamp(38, width - 38),
            next.dy.clamp(36, height - 52),
          );
          place[p.id] = next;
        }
      }
    }
    from = {for (final id in place.keys) id: start[id] ?? centre};
    to = place;
    if (animate && !MediaQuery.disableAnimationsOf(context)) {
      move.forward(from: 0);
    } else {
      move.value = 1;
    }
  }

  @override
  Widget build(BuildContext context) {
    final people = visible;
    final chosen = focus;
    final close = near;
    final person = people.where((p) => p.id == chosen).firstOrNull;
    return CardShell(
      title: person?.name ?? widget.title,
      detail:
          person?.role ??
          '${people.length} people by Chapter ${widget.chapter}. Tap one.',
      padding: const EdgeInsets.fromLTRB(0, 16, 0, 6),
      child: LayoutBuilder(
        builder: (context, box) {
          if (width != box.maxWidth) {
            width = box.maxWidth;
            settle(animate: false);
          }
          return GestureDetector(
            behavior: HitTestBehavior.opaque,
            onTap: () => widget.choose(null),
            child: SizedBox(
              height: height,
              child: Ambient(
                seconds: 9,
                builder: (context, turn, _) => AnimatedBuilder(
                  animation: move,
                  builder: (context, _) {
                    final spots = {
                      for (final (i, e) in now.entries.indexed)
                        e.key:
                            e.value +
                            Offset(
                              wave(turn, i * .17) * 2.4,
                              wave(turn, i * .29 + .25) * 2.8,
                            ),
                    };
                    return Stack(
                      clipBehavior: Clip.none,
                      children: [
                        Positioned.fill(
                          child: CustomPaint(
                            painter: _Threads(
                              ties,
                              spots,
                              chosen,
                              turn,
                              BookTint.of(context),
                            ),
                          ),
                        ),
                        for (final p in people)
                          _star(p, spots[p.id]!, chosen, close),
                      ],
                    );
                  },
                ),
              ),
            ),
          );
        },
      ),
    );
  }

  Widget _star(Person p, Offset at, String? chosen, Set<String> close) {
    final centre = p.id == chosen;
    final faded = chosen != null && !centre && !close.contains(p.id);
    final gone = p.gone <= widget.chapter;
    final tie = chosen == null || centre
        ? null
        : ties.where((b) => b.touches(chosen) && b.touches(p.id)).firstOrNull;
    final size = centre
        ? 84.0
        : faded
        ? 20.0
        : 50.0;
    return Positioned(
      left: at.dx - 56,
      top: at.dy - size / 2,
      width: 112,
      child: Semantics(
        button: true,
        label: '${p.name}, ${p.role}',
        excludeSemantics: true,
        child: GestureDetector(
          behavior: HitTestBehavior.opaque,
          onTap: () {
            Haptics.selection();
            widget.choose(centre ? null : p.id);
          },
          child: AnimatedOpacity(
            duration: motion(context, 300),
            opacity: faded
                ? .4
                : gone && !centre
                ? .55
                : 1,
            child: Column(
              mainAxisSize: MainAxisSize.min,
              children: [
                Medallion(
                  letter: p.short.replaceFirst('The ', '')[0],
                  color: gone
                      ? Color.lerp(hueFor(p.id), const Color(0xff777777), .75)!
                      : hueFor(p.id),
                  size: size,
                  dark: p.dark,
                  ring: centre,
                ),
                if (!faded && !centre) ...[
                  const SizedBox(height: 5),
                  Text(
                    p.short,
                    maxLines: 1,
                    style: type(
                      12.5,
                      weight: FontWeight.w600,
                      color: cardInk,
                      height: 1.15,
                    ).copyWith(shadows: _lift),
                  ),
                  if (tie != null)
                    Text(
                      tie.label,
                      maxLines: 1,
                      style: type(
                        12,
                        weight: FontWeight.w500,
                        color: Color.lerp(
                          Color(tie.kind.color),
                          Colors.white,
                          .25,
                        )!,
                        height: 1.2,
                      ).copyWith(shadows: _lift),
                    ),
                ],
              ],
            ),
          ),
        ),
      ),
    );
  }
}

class _Threads extends CustomPainter {
  _Threads(this.bonds, this.spots, this.focus, this.turn, this.tint);
  final List<Bond> bonds;
  final Map<String, Offset> spots;
  final String? focus;
  final double turn;
  final BookTint tint;

  @override
  void paint(Canvas canvas, Size size) {
    final random = math.Random(4);
    for (var i = 0; i < 46; i++) {
      final at = Offset(
        random.nextDouble() * size.width,
        random.nextDouble() * size.height,
      );
      final glint = .10 + .14 * (1 + wave(turn, random.nextDouble())) / 2;
      canvas.drawCircle(
        at,
        .5 + random.nextDouble() * .8,
        Paint()..color = Colors.white.withValues(alpha: glint),
      );
    }
    for (final (i, bond) in bonds.indexed) {
      final a = spots[bond.from], b = spots[bond.to];
      if (a == null || b == null) continue;
      final lit = focus == null || bond.touches(focus!);
      final color = Color(bond.kind.color);
      final normal = Offset(-(b - a).dy, (b - a).dx) * (i.isEven ? .10 : -.10);
      final bend =
          Offset.lerp(a, b, .5)! + (focus == null ? normal : Offset.zero);
      final path = Path()
        ..moveTo(a.dx, a.dy)
        ..quadraticBezierTo(bend.dx, bend.dy, b.dx, b.dy);
      if (lit) {
        canvas.drawPath(
          path,
          Paint()
            ..style = PaintingStyle.stroke
            ..strokeWidth = 7
            ..color = color.withValues(alpha: .12)
            ..maskFilter = const MaskFilter.blur(BlurStyle.normal, 5),
        );
      }
      canvas.drawPath(
        path,
        Paint()
          ..style = PaintingStyle.stroke
          ..strokeWidth = lit ? 1.5 : .8
          ..color = color.withValues(
            alpha: lit ? (focus == null ? .5 : .85) : .08,
          ),
      );
      if (lit && bond.kind == BondKind.danger) {
        for (final metric in path.computeMetrics()) {
          for (var k = 0; k < 3; k++) {
            final along = (turn * 3 + k / 3 + i * .13) % 1;
            final at = metric.getTangentForOffset(metric.length * along);
            if (at == null) continue;
            canvas.drawCircle(
              at.position,
              2.1,
              Paint()
                ..color = tint.glow.withValues(
                  alpha: math.sin(along * math.pi) * .95,
                )
                ..maskFilter = const MaskFilter.blur(BlurStyle.normal, 1.2),
            );
          }
        }
      }
    }
  }

  @override
  bool shouldRepaint(_Threads old) => true;
}
