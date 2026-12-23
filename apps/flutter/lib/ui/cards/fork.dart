import 'package:material_ui/material_ui.dart';

import '../haptics.dart';
import '../motion.dart';
import '../typography.dart';
import 'models.dart';
import 'recap.dart';
import 'shell.dart';
import 'vignette.dart';

class Fork extends StatelessWidget {
  const Fork({
    required this.moment,
    required this.scene,
    required this.source,
    required this.choices,
    required this.picked,
    required this.pick,
    super.key,
  });
  final String moment, scene, source;
  final List<Fields> choices;
  final int picked;
  final ValueChanged<int> pick;

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      ClipRRect(
        borderRadius: BorderRadius.circular(30),
        child: SizedBox(
          height: 292,
          child: Stack(
            fit: StackFit.expand,
            children: [
              Vignette(scene),
              const DecoratedBox(
                decoration: BoxDecoration(
                  gradient: LinearGradient(
                    begin: Alignment.topCenter,
                    end: Alignment.bottomCenter,
                    colors: [Color(0x00000000), Color(0xe6000000)],
                    stops: [.3, 1],
                  ),
                ),
              ),
              Padding(
                padding: const EdgeInsets.all(22),
                child: Column(
                  mainAxisAlignment: MainAxisAlignment.end,
                  crossAxisAlignment: CrossAxisAlignment.start,
                  spacing: 5,
                  children: [
                    Text(
                      source,
                      style: type(
                        14.5,
                        weight: FontWeight.w600,
                        color: const Color(0xffe2d6d6),
                      ),
                    ),
                    Text(
                      moment,
                      style: type(
                        25,
                        book: true,
                        weight: FontWeight.w500,
                        height: 1.17,
                        tracking: -.3,
                        optical: true,
                      ),
                    ),
                  ],
                ),
              ),
            ],
          ),
        ),
      ),
      SizedBox(
        height: 74,
        child: TweenAnimationBuilder<double>(
          tween: Tween(begin: 0, end: picked < 0 ? 0 : 1),
          duration: motion(context, 760),
          curve: Curves.easeInOutCubic,
          builder: (context, lit, _) => Ambient(
            seconds: 4,
            builder: (context, turn, _) => CustomPaint(
              painter: _Branches(
                choices.length,
                picked,
                lit,
                turn,
                BookTint.of(context),
              ),
            ),
          ),
        ),
      ),
      Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        spacing: 9,
        children: [
          for (final (i, choice) in choices.indexed)
            Expanded(
              child: Semantics(
                button: true,
                selected: picked == i,
                child: GestureDetector(
                  onTap: () {
                    Haptics.commit();
                    pick(i);
                  },
                  child: AnimatedOpacity(
                    duration: motion(context, 320),
                    opacity: picked >= 0 && picked != i ? .42 : 1,
                    child: AnimatedContainer(
                      duration: motion(context, 320),
                      curve: curve,
                      height: 128,
                      padding: const EdgeInsets.all(13),
                      alignment: Alignment.center,
                      decoration: BoxDecoration(
                        color: picked == i
                            ? Colors.white
                            : const Color(0xff211f24),
                        borderRadius: BorderRadius.circular(22),
                      ),
                      child: Text(
                        choice.text('label'),
                        textAlign: TextAlign.center,
                        style: type(
                          15,
                          weight: FontWeight.w600,
                          color: picked == i ? Colors.black : Colors.white,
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
  );
}

class _Branches extends CustomPainter {
  _Branches(this.count, this.picked, this.lit, this.turn, this.tint);
  final int count, picked;
  final double lit, turn;
  final BookTint tint;
  @override
  void paint(Canvas canvas, Size size) {
    for (var i = 0; i < count; i++) {
      final x = size.width * (i + .5) / count;
      final path = Path()
        ..moveTo(size.width / 2, 0)
        ..cubicTo(
          size.width / 2,
          size.height * .62,
          x,
          size.height * .3,
          x,
          size.height,
        );
      final on = i == picked;
      canvas.drawPath(
        path,
        Paint()
          ..style = PaintingStyle.stroke
          ..strokeWidth = 2
          ..color = Colors.white.withValues(
            alpha: picked < 0
                ? .34
                : on
                ? .3
                : .1,
          ),
      );
      for (final m in path.computeMetrics()) {
        if (on) {
          final part = m.extractPath(0, m.length * lit);
          for (final (w, blur) in [(9.0, 8.0), (3.0, 0.0)]) {
            canvas.drawPath(
              part,
              Paint()
                ..style = PaintingStyle.stroke
                ..strokeCap = StrokeCap.round
                ..strokeWidth = w
                ..color = blur > 0 ? tint.accent : tint.glow
                ..maskFilter = blur > 0
                    ? MaskFilter.blur(BlurStyle.normal, blur)
                    : null,
            );
          }
        }
        if (picked < 0) {
          final t = (turn + i * .33) % 1;
          final at = m.getTangentForOffset(m.length * t);
          if (at != null) {
            canvas.drawCircle(
              at.position,
              3,
              Paint()
                ..color = tint.glow.withValues(alpha: 1 - (t - .5).abs() * 1.7)
                ..maskFilter = const MaskFilter.blur(BlurStyle.solid, 4),
            );
          }
        }
      }
    }
  }

  @override
  bool shouldRepaint(_Branches old) => true;
}

class Ripples extends StatelessWidget {
  const Ripples({
    required this.title,
    required this.story,
    required this.changes,
    super.key,
  });
  final String title, story;
  final List<Fields> changes;
  @override
  Widget build(BuildContext context) =>
      ComeIntoView(child: CardShell(child: _words()));

  Widget _words() => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      Text(
        title,
        style: type(
          27,
          book: true,
          weight: FontWeight.w500,
          height: 1.13,
          tracking: -.5,
          optical: true,
        ),
      ),
      const SizedBox(height: 9),
      Reveal(
        story,
        style: type(17, color: const Color(0xffe4dfe4), height: 1.44),
      ),
      const SizedBox(height: 8),
      for (final (i, change) in changes.indexed)
        Entrance(
          delay: 700 + i * 260,
          child: Padding(
            padding: const EdgeInsets.only(top: 14),
            child: Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              spacing: 13,
              children: [
                Medallion(
                  letter: change.text('who')[0],
                  color: hueFor(change.text('who')),
                  size: 42,
                ),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text(
                        change.text('who'),
                        style: type(16.5, weight: FontWeight.w700),
                      ),
                      Text(
                        change.text('what'),
                        style: type(
                          16,
                          color: const Color(0xffc7c1c7),
                          height: 1.36,
                        ),
                      ),
                    ],
                  ),
                ),
              ],
            ),
          ),
        ),
    ],
  );
}
