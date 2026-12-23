import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/gestures.dart';
import 'package:material_ui/material_ui.dart';

import '../haptics.dart';
import '../motion.dart';
import '../scene/scene_view.dart';
import '../typography.dart';
import 'models.dart';
import 'shell.dart';
import 'world_paint.dart';

Color threadColor(List<Fields> people, String id) {
  final i = math.max(0, people.indexWhere((p) => p.text('id') == id));
  return HSLColor.fromAHSL(
    1,
    (28 + 290 * i / math.max(1, people.length)) % 360,
    .58,
    .67,
  ).toColor();
}

class Loom extends StatefulWidget {
  const Loom({
    required this.people,
    required this.moments,
    required this.at,
    required this.move,
    this.only = const [],
    super.key,
  });
  final List<Fields> people, moments;
  final int at;
  final List<String> only;
  final ValueChanged<int> move;
  @override
  State<Loom> createState() => _LoomState();
}

class _LoomState extends State<Loom> with SingleTickerProviderStateMixin {
  static const high = 308.0, gap = 122.0, knot = 28.0;
  late final spot = AnimationController.unbounded(vsync: this, value: -.9);
  late final List<Map<String, double>> rows = [
    for (final m in widget.moments) _row(m.words('who')),
  ];

  @override
  void initState() {
    super.initState();
    unawaited(Future<void>.delayed(const Duration(milliseconds: 350), enter));
  }

  void enter() {
    if (mounted) glide(widget.at, 1500);
  }

  @override
  void didUpdateWidget(Loom old) {
    super.didUpdateWidget(old);
    if (old.at != widget.at && widget.at != spot.value.round()) {
      glide(widget.at, 620);
    }
  }

  @override
  void dispose() {
    spot.dispose();
    super.dispose();
  }

  Map<String, double> _row(List<String> who) {
    final ids = [for (final p in widget.people) p.text('id')];
    final others = ids.where((id) => !who.contains(id)).toList();
    final mean =
        who.map(ids.indexOf).fold(0, (a, b) => a + b) / math.max(1, who.length);
    final cut = others.where((id) => ids.indexOf(id) < mean).length;
    final members = ids.where(who.contains).toList();
    final order = [...others.take(cut), ...members, ...others.skip(cut)];
    const pad = 24.0;
    final free = high - 34 - pad * 2 - knot * (members.length - 1);
    final loose = free / math.max(1, order.length - members.length);
    final out = <String, double>{};
    var y = pad;
    for (final (i, id) in order.indexed) {
      if (i > 0) {
        final tied = members.contains(id) && members.contains(order[i - 1]);
        y += tied ? knot : loose;
      }
      out[id] = y;
    }
    return out;
  }

  double height(String id, double s) {
    final last = rows.length - 1;
    final c = s.clamp(0, last).toDouble();
    final low = c.floor();
    final t = smooth((c - low - .2) / .6);
    return mixed(rows[low][id]!, rows[math.min(low + 1, last)][id]!, t);
  }

  void glide(int to, int ms) {
    final next = to.clamp(0, widget.moments.length - 1);
    unawaited(
      spot.animateTo(
        next.toDouble(),
        duration: motion(context, ms),
        curve: Curves.easeInOutCubic,
      ),
    );
    if (next != widget.at) {
      Haptics.select();
      widget.move(next);
    }
  }

  @override
  Widget build(BuildContext context) {
    final now = widget.moments[widget.at.clamp(0, widget.moments.length - 1)];
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        CardShell(
          padding: EdgeInsets.zero,
          child: LayoutBuilder(
            builder: (context, box) {
              final middle = box.maxWidth * .42;
              return GestureDetector(
                behavior: HitTestBehavior.opaque,
                dragStartBehavior: DragStartBehavior.down,
                onHorizontalDragUpdate: (d) =>
                    spot.value = (spot.value - d.delta.dx / gap).clamp(
                      -.35,
                      rows.length - .65,
                    ),
                onHorizontalDragEnd: (d) => glide(
                  (spot.value - d.velocity.pixelsPerSecond.dx / 1500).round(),
                  420,
                ),
                onTapUp: (d) => glide(
                  (spot.value + (d.localPosition.dx - middle) / gap).round(),
                  520,
                ),
                child: SizedBox(
                  height: high,
                  child: AnimatedBuilder(
                    animation: spot,
                    builder: (context, _) => Stack(
                      clipBehavior: Clip.hardEdge,
                      children: [
                        Positioned.fill(
                          child: CustomPaint(
                            painter: _LoomPainter(this, spot.value, middle),
                          ),
                        ),
                        for (final p in widget.people)
                          ..._rider(p, middle, context),
                      ],
                    ),
                  ),
                ),
              );
            },
          ),
        ),
        const SizedBox(height: 14),
        AnimatedSwitcher(
          duration: motion(context, 420),
          switchInCurve: curve,
          child: _Moment(now, key: ValueKey(widget.at)),
        ),
      ],
    );
  }

  (double, double) life(String id) {
    final first = widget.moments.indexWhere((m) => m.words('who').contains(id));
    final gone = widget.people
        .firstWhere((p) => p.text('id') == id)
        .whole('gone', 999);
    final end = widget.moments.lastIndexWhere((m) => m.whole('chapter') < gone);
    return (first - .3, gone > 900 ? 999 : end + .32);
  }

  double strength(String id) =>
      widget.only.isEmpty || widget.only.contains(id) ? 1 : .13;

  Iterable<Widget> _rider(Fields p, double middle, BuildContext context) sync* {
    final id = p.text('id');
    final (born, end) = life(id);
    final shown =
        smooth((spot.value - born) * 4 + .2) *
        (1 - smooth((spot.value - end) * 5));
    if (shown < .02) return;
    final y = height(id, spot.value);
    yield Positioned(
      left: middle - 14,
      top: y - 14,
      child: AnimatedOpacity(
        duration: motion(context, 320),
        opacity: (shown * strength(id)).clamp(0, 1),
        child: Row(
          spacing: 7,
          children: [
            Medallion(
              letter: p.text('name').characters.first,
              color: threadColor(widget.people, id),
              size: 28,
              dark: p.flag('dark'),
            ),
            Text(
              p.text('name'),
              style: type(13, weight: FontWeight.w600).copyWith(
                shadows: const [
                  Shadow(color: Color(0xff1a1418), blurRadius: 6),
                  Shadow(color: Color(0xff1a1418), blurRadius: 3),
                  Shadow(color: Color(0xff1a1418), blurRadius: 2),
                ],
              ),
            ),
          ],
        ),
      ),
    );
  }
}

class _Moment extends StatelessWidget {
  const _Moment(this.now, {super.key});
  final Fields now;
  @override
  Widget build(BuildContext context) => ClipRRect(
    borderRadius: BorderRadius.circular(28),
    child: SizedBox(
      height: 210,
      child: Stack(
        fit: StackFit.expand,
        children: [
          Positioned(
            left: 0,
            right: 0,
            top: 0,
            bottom: 46,
            child: SceneView(now['scene']),
          ),
          const DecoratedBox(
            decoration: BoxDecoration(
              gradient: LinearGradient(
                begin: Alignment.topCenter,
                end: Alignment.bottomCenter,
                colors: [
                  Color(0x00120e14),
                  Color(0xe6120e14),
                  Color(0xff120e14),
                ],
                stops: [.44, .7, .77],
              ),
            ),
          ),
          Padding(
            padding: const EdgeInsets.all(18),
            child: Column(
              mainAxisAlignment: MainAxisAlignment.end,
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  'Chapter ${now.whole('chapter')}',
                  style: type(13, color: const Color(0xffe6dfe2)),
                ),
                Text(
                  now.text('title'),
                  style: type(
                    24,
                    book: true,
                    weight: FontWeight.w500,
                    height: 1.15,
                  ),
                ),
                const SizedBox(height: 3),
                Text(
                  now.text('note'),
                  style: type(
                    14.5,
                    color: const Color(0xffe6dfe2),
                    height: 1.35,
                  ),
                ),
              ],
            ),
          ),
        ],
      ),
    ),
  );
}

class _LoomPainter extends CustomPainter {
  _LoomPainter(this.loom, this.spot, this.middle);
  final _LoomState loom;
  final double spot, middle;

  @override
  void paint(Canvas canvas, Size size) {
    final moments = loom.widget.moments;
    for (final (i, m) in moments.indexed) {
      final x = middle + (i - spot) * _LoomState.gap;
      if (x < -60 || x > size.width + 60) continue;
      final near = (1 - (i - spot).abs() * 1.6).clamp(0.0, 1.0);
      final who = m.words('who');
      final ys = [for (final id in who) loom.rows[i][id]!];
      if (ys.isEmpty) continue;
      final top = ys.reduce(math.min), low = ys.reduce(math.max);
      final loop = RRect.fromRectAndRadius(
        Rect.fromLTRB(x - 19, top - 19, x + 19, low + 19),
        const Radius.circular(20),
      );
      canvas.drawRRect(
        loop,
        Paint()..color = Color.fromRGBO(255, 255, 255, .035 + near * .07),
      );
      canvas.drawRRect(
        loop,
        linePaint(
          Color.fromRGBO(255, 255, 255, .13 + near * .32),
          1 + near * .6,
        ),
      );
      putWords(
        canvas,
        'Ch ${m.whole('chapter')}',
        Offset(x, size.height - 20),
        size: 12.5,
        side: 0,
        color: Color.lerp(const Color(0xff8d878c), Colors.white, near)!,
      );
    }
    for (final p in loom.widget.people) {
      final id = p.text('id');
      final (born, end) = loom.life(id);
      final color = p.flag('dark')
          ? const Color(0xffff4a3d)
          : threadColor(loom.widget.people, id);
      final strength = loom.strength(id);
      final from = math.max(0.0, middle + (born - spot) * _LoomState.gap);
      final to = math.min(size.width, middle + (end - spot) * _LoomState.gap);
      if (to <= from) continue;
      final past = Path(), ahead = Path();
      var pastOpen = false, aheadOpen = false;
      for (var x = from; x <= to; x += 5) {
        final y = loom.height(id, spot + (x - middle) / _LoomState.gap);
        if (x <= middle + 5) {
          pastOpen ? past.lineTo(x, y) : past.moveTo(x, y);
          pastOpen = true;
        }
        if (x >= middle) {
          aheadOpen ? ahead.lineTo(x, y) : ahead.moveTo(x, y);
          aheadOpen = true;
        }
      }
      canvas.drawPath(
        ahead,
        linePaint(color.withValues(alpha: .34 * strength), 2.2),
      );
      canvas.drawPath(
        past,
        linePaint(color.withValues(alpha: .2 * strength), 10),
      );
      canvas.drawPath(
        past,
        linePaint(
          Color.lerp(
            color,
            Colors.white,
            .12,
          )!.withValues(alpha: strength.clamp(.15, 1)),
          3.4,
        ),
      );
      if (end < 900 && to < size.width) {
        final y = loom.height(id, end);
        canvas.drawCircle(
          Offset(to, y),
          4,
          Paint()..color = color.withValues(alpha: .9 * strength),
        );
      }
    }
  }

  @override
  bool shouldRepaint(_LoomPainter old) => true;
}
