import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../haptics.dart';
import '../motion.dart';
import '../typography.dart';
import 'models.dart';
import 'shell.dart';
import 'world_paint.dart';

class Candles extends StatelessWidget {
  const Candles({
    required this.people,
    required this.secrets,
    required this.chapter,
    required this.secret,
    required this.choose,
    super.key,
  });
  final List<Fields> people, secrets;
  final int chapter, secret;
  final ValueChanged<int> choose;

  static double known(Fields secret, String id, int chapter) {
    var level = 0.0;
    for (final k in secret.rows('knows')) {
      if (k.text('who') == id && k.whole('since') <= chapter) {
        level = math.max(level, k.number('level', 1));
      }
    }
    return level;
  }

  @override
  Widget build(BuildContext context) {
    final at = secret.clamp(0, secrets.length - 1);
    final now = secrets[at];
    final lit = people
        .where((p) => known(now, p.text('id'), chapter) >= 1)
        .length;
    return CardShell(
      padding: const EdgeInsets.fromLTRB(0, 18, 0, 8),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          SizedBox(
            height: 108,
            child: Padding(
              padding: const EdgeInsets.symmetric(horizontal: 18),
              child: AnimatedSwitcher(
                duration: motion(context, 260),
                layoutBuilder: (a, b) =>
                    Stack(alignment: Alignment.topLeft, children: [...b, ?a]),
                child: Column(
                  key: ValueKey('$at$lit'),
                  crossAxisAlignment: CrossAxisAlignment.start,
                  spacing: 4,
                  children: [
                    Text(
                      now.text('title'),
                      style: type(
                        23,
                        book: true,
                        weight: FontWeight.w500,
                        height: 1.15,
                      ),
                    ),
                    Text(
                      chapter < now.whole('since', 1)
                          ? 'This hasn’t happened yet.'
                          : now.text('detail'),
                      style: type(14.5, color: cardQuiet, height: 1.36),
                    ),
                  ],
                ),
              ),
            ),
          ),
          for (final (i, p) in people.indexed) _row(context, p, i, at),
          Padding(
            padding: const EdgeInsets.only(left: 118, right: 12, top: 4),
            child: Row(
              children: [
                for (final (i, s) in secrets.indexed)
                  Expanded(
                    child: GestureDetector(
                      behavior: HitTestBehavior.opaque,
                      onTap: () => pick(i),
                      child: SizedBox(
                        height: 44,
                        child: Center(
                          child: AnimatedDefaultTextStyle(
                            duration: motion(context, 200),
                            style: type(
                              13,
                              weight: FontWeight.w600,
                              color: i == at ? Colors.white : cardQuiet,
                            ),
                            child: Text(s.text('short'), maxLines: 1),
                          ),
                        ),
                      ),
                    ),
                  ),
              ],
            ),
          ),
        ],
      ),
    );
  }

  void pick(int i) {
    Haptics.selection();
    choose(i);
  }

  Widget _row(BuildContext context, Fields p, int row, int at) {
    final id = p.text('id');
    final gone = p.whole('gone', 999) <= chapter;
    final here = p.whole('since', 1) <= chapter;
    return AnimatedOpacity(
      duration: motion(context, 420),
      opacity: here ? 1 : .22,
      child: SizedBox(
        height: 47,
        child: Row(
          children: [
            SizedBox(
              width: 118,
              child: Padding(
                padding: const EdgeInsets.only(left: 18),
                child: Text(
                  p.text('name'),
                  maxLines: 1,
                  style: type(
                    14.5,
                    weight: id == 'you' ? FontWeight.w700 : FontWeight.w500,
                    color: gone
                        ? const Color(0xff7d777c)
                        : id == 'you'
                        ? const Color(0xffffd9a0)
                        : Colors.white,
                  ),
                ),
              ),
            ),
            for (final (i, s) in secrets.indexed)
              Expanded(
                child: GestureDetector(
                  behavior: HitTestBehavior.opaque,
                  onTap: () => pick(i),
                  child: TweenAnimationBuilder<double>(
                    tween: Tween(
                      begin: 0,
                      end: gone || !here ? 0 : known(s, id, chapter),
                    ),
                    duration: motion(context, 700),
                    curve: Curves.easeOutCubic,
                    builder: (context, level, _) => Ambient(
                      seconds: 4,
                      builder: (context, turn, _) => CustomPaint(
                        size: const Size(double.infinity, 47),
                        painter: _Candle(level, turn, row * 3 + i, i == at),
                      ),
                    ),
                  ),
                ),
              ),
            const SizedBox(width: 12),
          ],
        ),
      ),
    );
  }
}

class _Candle extends CustomPainter {
  const _Candle(this.level, this.turn, this.seed, this.chosen);
  final double level, turn;
  final int seed;
  final bool chosen;

  @override
  void paint(Canvas canvas, Size size) {
    final x = size.width / 2;
    final flick =
        1 +
        .1 * wave(turn * 3, scatter(seed)) +
        .06 * wave(turn * 7, scatter(seed + 5));
    final sway = 1.4 * wave(turn * 2, scatter(seed + 2));
    if (chosen) {
      canvas.drawRect(
        Rect.fromCenter(
          center: size.center(Offset.zero),
          width: size.width,
          height: size.height,
        ),
        Paint()..color = const Color(0x0fffffff),
      );
    }
    const base = 41.0;
    final wick = Offset(x, base - 14);
    if (level > .02) {
      canvas.drawCircle(
        wick - const Offset(0, 6),
        23 * level * flick,
        Paint()
          ..shader =
              RadialGradient(
                colors: [
                  Color.fromRGBO(255, 165, 74, .5 * level),
                  const Color(0x00ff8a3c),
                ],
              ).createShader(
                Rect.fromCircle(
                  center: wick - const Offset(0, 6),
                  radius: 23 * level * flick,
                ),
              ),
      );
    }
    canvas.drawRRect(
      RRect.fromRectAndRadius(
        Rect.fromLTWH(x - 5, base - 12, 10, 16),
        const Radius.circular(2.5),
      ),
      Paint()
        ..color = Color.lerp(
          const Color(0xff3b3538),
          const Color(0xfff3dfc0),
          level,
        )!,
    );
    canvas.drawLine(
      Offset(x, base - 12),
      wick,
      linePaint(const Color(0xff6a5a50), 1.4),
    );
    if (level > .02) {
      final h = 21 * level * flick;
      Path flame(double k) => Path()
        ..moveTo(x, wick.dy + 1)
        ..cubicTo(
          x - 6 * level * k,
          wick.dy - h * .25,
          x - 3 * k + sway,
          wick.dy - h * .6 * k,
          x + sway,
          wick.dy - h * k,
        )
        ..cubicTo(
          x + 3 * k + sway,
          wick.dy - h * .6 * k,
          x + 6 * level * k,
          wick.dy - h * .25,
          x,
          wick.dy + 1,
        );
      canvas.drawPath(flame(1), Paint()..color = const Color(0xffff9a3d));
      canvas.drawPath(flame(.62), Paint()..color = const Color(0xfffff2c4));
    }
  }

  @override
  bool shouldRepaint(_Candle old) =>
      level > 0 || old.level != level || old.chosen != chosen;
}
