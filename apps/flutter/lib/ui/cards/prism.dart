import 'package:material_ui/material_ui.dart';

import '../haptics.dart';
import '../motion.dart';
import '../typography.dart';
import 'models.dart';
import 'shell.dart';
import 'world_paint.dart';

class Prism extends StatelessWidget {
  const Prism({
    required this.title,
    required this.word,
    required this.meaning,
    required this.versions,
    required this.at,
    required this.choose,
    super.key,
  });
  final String title, word, meaning;
  final List<Fields> versions;
  final int at;
  final ValueChanged<int> choose;

  static const row = 52.0;
  static const colors = [
    Color(0xffff8a73),
    Color(0xffffcf70),
    Color(0xff83dba0),
    Color(0xff8bbcff),
  ];

  @override
  Widget build(BuildContext context) {
    final now = versions[at.clamp(0, versions.length - 1)];
    final high = row * versions.length;
    return CardShell(
      title: title,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          SizedBox(
            height: high,
            child: Stack(
              children: [
                Positioned.fill(
                  child: Ambient(
                    seconds: 5,
                    builder: (context, turn, _) =>
                        CustomPaint(painter: _Light(versions.length, at, turn)),
                  ),
                ),
                Positioned(
                  left: 0,
                  top: high / 2 - 42,
                  child: Text(
                    word,
                    style: type(
                      20,
                      book: true,
                      weight: FontWeight.w600,
                      height: 1.1,
                    ),
                  ),
                ),
                Positioned(
                  left: 0,
                  top: high / 2 + 14,
                  width: 96,
                  child: Text(
                    meaning,
                    style: type(12.5, color: cardQuiet, height: 1.25),
                  ),
                ),
                for (final (i, v) in versions.indexed)
                  Positioned(
                    left: 178,
                    right: 0,
                    top: row * i,
                    height: row,
                    child: GestureDetector(
                      behavior: HitTestBehavior.opaque,
                      onTap: () {
                        Haptics.selection();
                        choose(i);
                      },
                      child: Align(
                        alignment: Alignment.centerLeft,
                        child: Text(
                          v.text('phrase'),
                          maxLines: 2,
                          style: type(
                            17,
                            book: true,
                            weight: i == at ? FontWeight.w600 : FontWeight.w400,
                            color: i == at
                                ? Colors.white
                                : Color.lerp(colors[i % 4], Colors.white, .35)!,
                            height: 1.1,
                          ),
                        ),
                      ),
                    ),
                  ),
              ],
            ),
          ),
          const SizedBox(height: 14),
          SizedBox(
            height: 122,
            child: AnimatedSwitcher(
              duration: motion(context, 300),
              layoutBuilder: (a, b) =>
                  Stack(alignment: Alignment.topLeft, children: [...b, ?a]),
              child: Column(
                key: ValueKey(at),
                crossAxisAlignment: CrossAxisAlignment.start,
                spacing: 6,
                children: [
                  Text(
                    now.text('line'),
                    style: type(18.5, book: true, height: 1.38),
                  ),
                  Text(
                    now.text('who'),
                    style: type(
                      13,
                      weight: FontWeight.w600,
                      color: colors[at % 4],
                    ),
                  ),
                ],
              ),
            ),
          ),
        ],
      ),
    );
  }
}

class _Light extends CustomPainter {
  const _Light(this.count, this.at, this.turn);
  final int count, at;
  final double turn;
  @override
  void paint(Canvas canvas, Size size) {
    final y = size.height / 2;
    const x = 118.0;
    canvas.drawLine(
      Offset(0, y),
      Offset(x, y),
      glowPaint(Colors.white54, 5, 5),
    );
    canvas.drawLine(Offset(0, y), Offset(x, y), linePaint(Colors.white, 2.4));
    for (var i = 0; i < count; i++) {
      final color = Prism.colors[i % 4];
      final to = Offset(172, Prism.row * (i + .5));
      final chosen = i == at;
      final ray = Path()
        ..moveTo(x + 4, y)
        ..lineTo(to.dx, to.dy - (chosen ? 9 : 5))
        ..lineTo(to.dx, to.dy + (chosen ? 9 : 5))
        ..close();
      if (chosen) {
        canvas.drawPath(ray, glowPaint(color, 10));
      }
      canvas.drawPath(
        ray,
        Paint()..color = color.withValues(alpha: chosen ? .95 : .42),
      );
      if (chosen) {
        canvas.drawCircle(
          Offset.lerp(Offset(x, y), to, turn)!,
          3,
          Paint()..color = Colors.white,
        );
      }
    }
    final glass = Path()
      ..moveTo(x, y - 34)
      ..lineTo(x + 28, y + 24)
      ..lineTo(x - 28, y + 24)
      ..close();
    canvas.drawPath(
      glass,
      Paint()
        ..shader = const LinearGradient(
          begin: Alignment.topLeft,
          end: Alignment.bottomRight,
          colors: [Color(0x99ffffff), Color(0x22ffffff), Color(0x66bcd4ff)],
        ).createShader(glass.getBounds()),
    );
    canvas.drawPath(glass, linePaint(const Color(0xccffffff), 1.4));
  }

  @override
  bool shouldRepaint(_Light old) => true;
}
