import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../haptics.dart';
import '../motion.dart';
import '../typography.dart';
import 'models.dart';
import 'recap.dart';
import 'shell.dart';

class Portrait extends StatelessWidget {
  const Portrait({
    required this.name,
    required this.role,
    required this.color,
    required this.states,
    required this.chapter,
    super.key,
  });
  final String name, role;
  final Color color;
  final List<Fields> states;
  final int chapter;

  @override
  Widget build(BuildContext context) {
    final state = states.lastWhere(
      (s) => s.whole('from', 1) <= chapter,
      orElse: () => states.isEmpty ? const {} : states.first,
    );
    return Column(
      children: [
        SizedBox(
          height: 236,
          child: Ambient(
            seconds: 14,
            builder: (context, turn, child) => CustomPaint(
              painter: _Aura(turn, color, state.number('unease', .3)),
              child: child,
            ),
            child: Center(
              child: Medallion(letter: name[0], color: color, size: 132),
            ),
          ),
        ),
        Text(
          name,
          style: type(34, weight: FontWeight.w700, tracking: -1, height: 1.1),
        ),
        const SizedBox(height: 4),
        Text(role, style: type(16, color: const Color(0xffcfc9cf))),
        const SizedBox(height: 22),
        SizedBox(
          height: 132,
          child: AnimatedSwitcher(
            duration: motion(context, 360),
            child: Column(
              key: ValueKey(state.text('mood')),
              children: [
                Text(
                  state.text('mood'),
                  textAlign: TextAlign.center,
                  style: type(
                    27,
                    book: true,
                    weight: FontWeight.w500,
                    height: 1.15,
                    tracking: -.4,
                    optical: true,
                  ),
                ),
                const SizedBox(height: 8),
                Padding(
                  padding: const EdgeInsets.symmetric(horizontal: 14),
                  child: Reveal(
                    state.text('note'),
                    align: TextAlign.center,
                    style: type(
                      16.5,
                      color: const Color(0xffdcd6dc),
                      height: 1.4,
                    ),
                  ),
                ),
              ],
            ),
          ),
        ),
      ],
    );
  }
}

class _Aura extends CustomPainter {
  _Aura(this.turn, this.color, this.unease);
  final double turn, unease;
  final Color color;
  @override
  void paint(Canvas canvas, Size size) {
    final c = size.center(Offset.zero);
    for (var ring = 0; ring < 4; ring++) {
      final path = Path();
      final r = 78.0 + ring * 12;
      for (var i = 0; i <= 120; i++) {
        final a = i / 120 * math.pi * 2;
        final wobble =
            math.sin(
                  a * 3 + turn * math.pi * 2 * (ring.isEven ? 1 : -1) + ring,
                ) *
                (2 + unease * 9) +
            math.sin(a * 7 - turn * math.pi * 4 + ring * 2) * unease * 6;
        final at = c + Offset(math.cos(a), math.sin(a)) * (r + wobble);
        i == 0 ? path.moveTo(at.dx, at.dy) : path.lineTo(at.dx, at.dy);
      }
      canvas.drawPath(
        path..close(),
        Paint()
          ..style = PaintingStyle.stroke
          ..strokeWidth = 1.4
          ..color = Color.lerp(
            color,
            const Color(0xffff5a4d),
            unease,
          )!.withValues(alpha: .7 - ring * .15),
      );
    }
    canvas.drawCircle(
      c,
      120,
      Paint()
        ..shader = RadialGradient(
          colors: [color.withValues(alpha: .4), color.withValues(alpha: 0)],
        ).createShader(Rect.fromCircle(center: c, radius: 120)),
    );
  }

  @override
  bool shouldRepaint(_Aura old) => true;
}

class Presence extends StatelessWidget {
  const Presence({
    required this.title,
    required this.levels,
    required this.chapter,
    required this.place,
    required this.move,
    required this.color,
    super.key,
  });
  final String title;
  final List<double> levels;
  final int chapter, place;
  final ValueChanged<int> move;
  final Color color;

  @override
  Widget build(BuildContext context) => CardShell(
    title: title,
    detail: 'Chapter $chapter',
    child: LayoutBuilder(
      builder: (context, box) {
        void pick(double x) {
          final next = (x / box.maxWidth * levels.length).ceil().clamp(
            1,
            place,
          );
          if (next == chapter) return;
          Haptics.selection();
          move(next);
        }

        return GestureDetector(
          behavior: HitTestBehavior.opaque,
          onTapDown: (d) => pick(d.localPosition.dx),
          onHorizontalDragUpdate: (d) => pick(d.localPosition.dx),
          child: SizedBox(
            height: 92,
            child: Row(
              crossAxisAlignment: CrossAxisAlignment.end,
              spacing: 3,
              children: [
                for (final (i, level) in levels.indexed)
                  Expanded(
                    child: TweenAnimationBuilder<double>(
                      tween: Tween(begin: 0, end: i < place ? level : 0),
                      duration: motion(context, 700 + i * 34),
                      curve: const Cubic(.2, 1.1, .3, 1),
                      builder: (context, v, _) => AnimatedContainer(
                        duration: motion(context, 200),
                        height: 5 + v * 86,
                        decoration: BoxDecoration(
                          borderRadius: BorderRadius.circular(5),
                          color: i >= place
                              ? const Color(0x24ffffff)
                              : i == chapter - 1
                              ? Colors.white
                              : color.withValues(alpha: level == 0 ? .28 : .8),
                        ),
                      ),
                    ),
                  ),
              ],
            ),
          ),
        );
      },
    ),
  );
}

class Passage extends StatelessWidget {
  const Passage({
    required this.text,
    required this.source,
    this.mark = '',
    this.open,
    super.key,
  });
  final String text, source, mark;
  final VoidCallback? open;

  @override
  Widget build(BuildContext context) {
    final tint = BookTint.of(context);
    final at = mark.isEmpty ? -1 : text.indexOf(mark);
    final style = type(
      21,
      book: true,
      color: const Color(0xff2a1d15),
      height: 1.42,
      optical: true,
    );
    return Entrance(
      child: GestureDetector(
        onTap: open,
        child: Container(
          padding: const EdgeInsets.fromLTRB(24, 24, 24, 18),
          decoration: BoxDecoration(
            borderRadius: BorderRadius.circular(28),
            gradient: LinearGradient(
              begin: Alignment.topLeft,
              end: Alignment.bottomRight,
              colors: [
                tint.paper,
                Color.lerp(tint.paper, const Color(0xffb99b78), .3)!,
              ],
            ),
          ),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              TweenAnimationBuilder<double>(
                tween: Tween(begin: 0, end: 1),
                duration: motion(context, 1500),
                curve: const Interval(.35, 1, curve: Curves.easeInOut),
                builder: (context, sweep, _) => Text.rich(
                  TextSpan(
                    style: style,
                    children: at < 0
                        ? [TextSpan(text: text)]
                        : [
                            TextSpan(text: text.substring(0, at)),
                            for (final (i, letter) in mark.characters.indexed)
                              TextSpan(
                                text: letter,
                                style: TextStyle(
                                  backgroundColor:
                                      i <= sweep * mark.length && sweep > 0
                                      ? const Color(0x99ffc857)
                                      : const Color(0x00ffc857),
                                ),
                              ),
                            TextSpan(text: text.substring(at + mark.length)),
                          ],
                  ),
                ),
              ),
              const SizedBox(height: 16),
              Row(
                children: [
                  Expanded(
                    child: Text(
                      source,
                      style: type(
                        14.5,
                        weight: FontWeight.w600,
                        color: const Color(0xff7a5b45),
                      ),
                    ),
                  ),
                  if (open != null)
                    Text(
                      'Read this page',
                      style: type(
                        14.5,
                        weight: FontWeight.w600,
                        color: const Color(0xffa52a26),
                      ),
                    ),
                ],
              ),
            ],
          ),
        ),
      ),
    );
  }
}

class Versus extends StatelessWidget {
  const Versus({
    required this.left,
    required this.right,
    required this.rows,
    super.key,
  });
  final String left, right;
  final List<Fields> rows;

  @override
  Widget build(BuildContext context) => CardShell(
    child: Column(
      children: [
        Row(
          mainAxisAlignment: MainAxisAlignment.spaceBetween,
          children: [
            for (final name in [left, right])
              Column(
                spacing: 7,
                children: [
                  Medallion(letter: name[0], color: hueFor(name), size: 62),
                  Text(name, style: type(17, weight: FontWeight.w700)),
                ],
              ),
          ],
        ),
        const SizedBox(height: 14),
        for (final (i, row) in rows.indexed) ...[
          const SizedBox(height: 12),
          Text(
            row.text('label'),
            style: type(15, color: const Color(0xffd6d0d6)),
          ),
          const SizedBox(height: 7),
          TweenAnimationBuilder<double>(
            tween: Tween(begin: 0, end: 1),
            duration: motion(context, 800 + i * 160),
            curve: const Cubic(.16, 1, .3, 1),
            builder: (context, v, _) => Row(
              spacing: 5,
              children: [
                for (final (key, name, end) in [
                  ('left', left, Alignment.centerRight),
                  ('right', right, Alignment.centerLeft),
                ])
                  Expanded(
                    child: Container(
                      height: 13,
                      alignment: end,
                      decoration: BoxDecoration(
                        color: const Color(0x14ffffff),
                        borderRadius: BorderRadius.circular(8),
                      ),
                      child: FractionallySizedBox(
                        widthFactor: row.number(key) * v,
                        heightFactor: 1,
                        child: DecoratedBox(
                          decoration: BoxDecoration(
                            color: hueFor(name),
                            borderRadius: BorderRadius.circular(8),
                          ),
                        ),
                      ),
                    ),
                  ),
              ],
            ),
          ),
        ],
      ],
    ),
  );
}
