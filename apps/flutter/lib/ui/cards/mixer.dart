import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../haptics.dart';
import '../motion.dart';
import '../typography.dart';
import 'models.dart';
import 'recap.dart';
import 'shell.dart';

class MoodMixer extends StatelessWidget {
  const MoodMixer({
    required this.books,
    required this.moods,
    required this.levels,
    required this.change,
    required this.choose,
    super.key,
  });
  final List<Fields> books, moods;
  final Fields levels;
  final void Function(String mood, double level) change;
  final ValueChanged<String> choose;

  double distance(Fields book) {
    var sum = 0.0;
    for (final mood in moods) {
      final id = mood.text('id');
      final gap = book.number(id, .5) - levels.number(id, .5);
      sum += gap * gap;
    }
    return math.sqrt(sum / math.max(1, moods.length));
  }

  @override
  Widget build(BuildContext context) {
    final ranked = [...books]
      ..sort((a, b) => distance(a).compareTo(distance(b)));
    final best = ranked.first;
    final fit = ((1 - distance(best) * 1.1) * 100).clamp(0, 99).round();
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        LayoutBuilder(
          builder: (context, box) => SizedBox(
            height: 296,
            child: Stack(
              clipBehavior: Clip.none,
              children: [
                for (final book in books.reversed)
                  if (ranked.indexOf(book) > 2)
                    _cover(context, book, ranked.indexOf(book), box.maxWidth),
                for (final rank in [2, 1, 0])
                  if (rank < ranked.length)
                    _cover(context, ranked[rank], rank, box.maxWidth),
              ],
            ),
          ),
        ),
        const SizedBox(height: 14),
        AnimatedSwitcher(
          duration: motion(context, 280),
          child: Column(
            key: ValueKey(best.text('title')),
            children: [
              Text(
                best.text('title'),
                textAlign: TextAlign.center,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: type(26, weight: FontWeight.w700, tracking: -.7),
              ),
              Text(
                best.text('author'),
                style: type(16, color: const Color(0xffcac4ca)),
              ),
              const SizedBox(height: 10),
              SizedBox(
                height: 66,
                child: Text(
                  best.text('why'),
                  textAlign: TextAlign.center,
                  maxLines: 3,
                  style: type(16, color: const Color(0xffe9e5e9), height: 1.38),
                ),
              ),
            ],
          ),
        ),
        const SizedBox(height: 10),
        CardShell(
          child: Column(
            spacing: 17,
            children: [
              for (final mood in moods)
                _Fader(
                  mood,
                  levels.number(mood.text('id'), .5),
                  (v) => change(mood.text('id'), v),
                ),
            ],
          ),
        ),
        const SizedBox(height: 14),
        BigButton(
          'Start this one · $fit% you',
          () => choose(best.text('title')),
        ),
      ],
    );
  }

  Widget _cover(BuildContext context, Fields book, int rank, double width) {
    const seats = [
      (0.0, 1.0),
      (-1.0, .76),
      (1.0, .76),
      (-1.62, .56),
      (1.62, .56),
    ];
    final (side, scale) = rank < seats.length
        ? seats[rank]
        : (rank.isEven ? 2.1 : -2.1, .4);
    const w = 172.0, h = 258.0;
    return AnimatedPositioned(
      key: ValueKey(book.text('title')),
      duration: motion(context, 620),
      curve: const Cubic(.2, 1.1, .3, 1),
      left: width / 2 - w / 2 + side * width * .255,
      top: 14,
      width: w,
      height: h,
      child: TweenAnimationBuilder<double>(
        tween: Tween(end: side),
        duration: motion(context, 620),
        curve: const Cubic(.2, 1, .3, 1),
        builder: (context, turn, child) => Transform(
          alignment: Alignment.center,
          transform: Matrix4.identity()
            ..setEntry(3, 2, .0012)
            ..rotateY(-turn * .42),
          child: child,
        ),
        child: AnimatedScale(
          duration: motion(context, 620),
          curve: const Cubic(.2, 1.1, .3, 1),
          scale: scale,
          child: AnimatedOpacity(
            duration: motion(context, 420),
            opacity: rank > 4 ? 0 : 1 - rank * .09,
            child: DecoratedBox(
              decoration: BoxDecoration(
                borderRadius: BorderRadius.circular(10),
                boxShadow: [
                  BoxShadow(
                    color: Colors.black.withValues(alpha: rank == 0 ? .7 : .4),
                    blurRadius: rank == 0 ? 40 : 20,
                    offset: const Offset(0, 18),
                  ),
                ],
              ),
              child: ClipRRect(
                borderRadius: BorderRadius.circular(10),
                child: Image.asset(book.text('cover'), fit: BoxFit.cover),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

class _Fader extends StatelessWidget {
  const _Fader(this.mood, this.level, this.change);
  final Fields mood;
  final double level;
  final ValueChanged<double> change;
  @override
  Widget build(BuildContext context) {
    final color = Color(mood.whole('color', 0xffffffff));
    return LayoutBuilder(
      builder: (context, box) {
        void pick(double x) {
          final next = (x / box.maxWidth).clamp(0.0, 1.0);
          if ((next * 10).round() != (level * 10).round()) Haptics.selection();
          change(next);
        }

        return Semantics(
          slider: true,
          label: '${mood.text('low')} to ${mood.text('high')}',
          value: '${(level * 100).round()}%',
          onIncrease: () => change(math.min(1, level + .1)),
          onDecrease: () => change(math.max(0, level - .1)),
          child: GestureDetector(
            behavior: HitTestBehavior.opaque,
            onTapDown: (d) => pick(d.localPosition.dx),
            onHorizontalDragUpdate: (d) => pick(d.localPosition.dx),
            child: Column(
              children: [
                Row(
                  mainAxisAlignment: MainAxisAlignment.spaceBetween,
                  children: [
                    for (final (key, near) in [
                      ('low', 1 - level),
                      ('high', level),
                    ])
                      Text(
                        mood.text(key),
                        style: type(
                          15,
                          weight: FontWeight.w600,
                          color: Color.lerp(
                            const Color(0xff8f8a90),
                            Colors.white,
                            near,
                          )!,
                        ),
                      ),
                  ],
                ),
                const SizedBox(height: 7),
                SizedBox(
                  height: 26,
                  width: double.infinity,
                  child: CustomPaint(painter: _FaderPainter(level, color)),
                ),
              ],
            ),
          ),
        );
      },
    );
  }
}

class _FaderPainter extends CustomPainter {
  _FaderPainter(this.v, this.color);
  final double v;
  final Color color;
  @override
  void paint(Canvas canvas, Size size) {
    const count = 34;
    final x = 9 + (size.width - 18) * v;
    for (var i = 0; i < count; i++) {
      final at = size.width * (i + .5) / count;
      final near = math.exp(-math.pow((at - x) / 34, 2));
      final h = 5 + near * 17;
      canvas.drawRRect(
        RRect.fromRectAndRadius(
          Rect.fromCenter(center: Offset(at, 13), width: 3.4, height: h),
          const Radius.circular(3),
        ),
        Paint()
          ..color = Color.lerp(
            at <= x ? color.withValues(alpha: .75) : const Color(0x30ffffff),
            Colors.white,
            near * .8,
          )!,
      );
    }
  }

  @override
  bool shouldRepaint(_FaderPainter old) => old.v != v;
}
