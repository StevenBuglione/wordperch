import 'package:material_ui/material_ui.dart';

import '../glass_surface.dart';
import '../haptics.dart';
import '../typography.dart';
import 'recap.dart';
import 'shell.dart';

class GuideBar extends StatelessWidget {
  const GuideBar({
    required this.line,
    required this.speaking,
    required this.done,
    required this.asks,
    required this.toggle,
    required this.ask,
    super.key,
  });
  final String line;
  final bool speaking;
  final double done;
  final List<String> asks;
  final VoidCallback toggle;
  final ValueChanged<String> ask;

  @override
  Widget build(BuildContext context) {
    final tint = BookTint.of(context);
    return Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: 10,
      children: [
        GlassSurface(
          radius: 28,
          overArtwork: true,
          child: Padding(
            padding: const EdgeInsets.fromLTRB(20, 16, 12, 14),
            child: Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Expanded(
                  child: ConstrainedBox(
                    constraints: const BoxConstraints(minHeight: 76),
                    child: Reveal(
                      line,
                      key: ValueKey(line),
                      style: type(17.5, height: 1.38),
                    ),
                  ),
                ),
                Semantics(
                  button: true,
                  label: speaking ? 'Pause' : 'Play',
                  child: GestureDetector(
                    behavior: HitTestBehavior.opaque,
                    onTap: () {
                      Haptics.press();
                      toggle();
                    },
                    child: SizedBox.square(
                      dimension: 60,
                      child: Ambient(
                        seconds: 2,
                        builder: (context, turn, _) => CustomPaint(
                          painter: _VoicePainter(
                            turn,
                            speaking,
                            done,
                            tint.accent,
                          ),
                        ),
                      ),
                    ),
                  ),
                ),
              ],
            ),
          ),
        ),
        SizedBox(
          height: 44,
          child: ListView(
            scrollDirection: Axis.horizontal,
            clipBehavior: Clip.none,
            children: [
              for (final item in asks)
                Padding(
                  padding: const EdgeInsets.only(right: 8),
                  child: GestureDetector(
                    onTap: () {
                      Haptics.press();
                      ask(item);
                    },
                    child: Container(
                      alignment: Alignment.center,
                      padding: const EdgeInsets.symmetric(horizontal: 15),
                      decoration: BoxDecoration(
                        color: const Color(0xf02b292e),
                        borderRadius: BorderRadius.circular(24),
                      ),
                      child: Text(
                        item,
                        style: type(15, weight: FontWeight.w500),
                      ),
                    ),
                  ),
                ),
            ],
          ),
        ),
      ],
    );
  }
}

class _VoicePainter extends CustomPainter {
  _VoicePainter(this.turn, this.speaking, this.done, this.color);
  final double turn, done;
  final bool speaking;
  final Color color;
  @override
  void paint(Canvas canvas, Size size) {
    final c = size.center(Offset.zero);
    canvas
      ..drawCircle(
        c,
        27,
        Paint()
          ..style = PaintingStyle.stroke
          ..strokeWidth = 3
          ..color = const Color(0x26ffffff),
      )
      ..drawArc(
        Rect.fromCircle(center: c, radius: 27),
        -1.5708,
        6.2832 * done.clamp(0, 1),
        false,
        Paint()
          ..style = PaintingStyle.stroke
          ..strokeWidth = 3
          ..strokeCap = StrokeCap.round
          ..color = color,
      );
    if (!speaking) {
      canvas.drawPath(
        Path()
          ..moveTo(c.dx - 7, c.dy - 11)
          ..lineTo(c.dx + 12, c.dy)
          ..lineTo(c.dx - 7, c.dy + 11)
          ..close(),
        Paint()..color = Colors.white,
      );
      return;
    }
    for (var i = 0; i < 5; i++) {
      final high = 5 + 8 * (wave(turn * (1 + i % 3), i * .23) + 1) / 2;
      canvas.drawLine(
        c.translate((i - 2) * 6.5, -high),
        c.translate((i - 2) * 6.5, high),
        Paint()
          ..strokeWidth = 3.4
          ..strokeCap = StrokeCap.round
          ..color = Colors.white,
      );
    }
  }

  @override
  bool shouldRepaint(_VoicePainter old) => true;
}
