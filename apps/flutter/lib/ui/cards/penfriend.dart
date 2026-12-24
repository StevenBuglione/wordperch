import 'package:material_ui/material_ui.dart';

import '../motion.dart';
import '../scene/scene_view.dart';
import '../typography.dart';
import '../wp_glyph.dart';
import 'recap.dart';
import 'shell.dart';
import 'source.dart';
import 'world_paint.dart';

class PenFriend extends StatelessWidget {
  const PenFriend({
    required this.name,
    required this.limit,
    required this.scene,
    required this.asked,
    required this.answer,
    required this.source,
    required this.thinking,
    super.key,
  });
  final String name, limit, asked, answer, source;
  final Object? scene;
  final bool thinking;

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      SizedBox(
        height: 322,
        child: Stack(
          clipBehavior: Clip.none,
          children: [
            Positioned(
              left: -16,
              right: -16,
              top: -70,
              bottom: 0,
              child: ShaderMask(
                blendMode: BlendMode.dstIn,
                shaderCallback: (r) => const LinearGradient(
                  begin: Alignment.topCenter,
                  end: Alignment.bottomCenter,
                  colors: [
                    Color(0x00ffffff),
                    Color(0x66ffffff),
                    Colors.white,
                    Colors.white,
                    Color(0x00ffffff),
                  ],
                  stops: [0, .2, .46, .9, 1],
                ).createShader(r),
                child: SceneView(scene, step: thinking ? 1 : 0),
              ),
            ),
            Positioned(
              left: 4,
              top: 0,
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(
                    name,
                    style: type(
                      28,
                      weight: FontWeight.w700,
                      tracking: -.7,
                      height: 1.1,
                    ),
                  ),
                  const SizedBox(height: 5),
                  Row(
                    spacing: 6,
                    children: [
                      WpGlyph(
                        SourceKind.guess.icon,
                        size: 15,
                        color: SourceKind.guess.color,
                      ),
                      Text(
                        'Imagined. $limit',
                        style: type(13.5, color: const Color(0xffd6cfd3)),
                      ),
                    ],
                  ),
                ],
              ),
            ),
          ],
        ),
      ),
      Transform.translate(
        offset: const Offset(0, -26),
        child: _Letter(asked, answer, source, thinking),
      ),
    ],
  );
}

class _Letter extends StatelessWidget {
  const _Letter(this.asked, this.answer, this.source, this.thinking);
  final String asked, answer, source;
  final bool thinking;
  @override
  Widget build(BuildContext context) => AnimatedSize(
    duration: motion(context, 420),
    curve: curve,
    alignment: Alignment.topCenter,
    child: Container(
      constraints: const BoxConstraints(minHeight: 230),
      padding: const EdgeInsets.fromLTRB(24, 22, 24, 20),
      decoration: BoxDecoration(
        borderRadius: BorderRadius.circular(5),
        gradient: const LinearGradient(
          begin: Alignment.topCenter,
          end: Alignment.bottomCenter,
          colors: [Color(0xfffdf2dd), Color(0xffecd6b3)],
        ),
        boxShadow: const [
          BoxShadow(
            color: Color(0xaa000000),
            blurRadius: 34,
            offset: Offset(0, 16),
          ),
        ],
      ),
      child: Column(
        key: ValueKey('$asked$thinking'),
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Text(
            asked,
            style: type(
              14.5,
              weight: FontWeight.w600,
              color: const Color(0xff8f5b3c),
            ),
          ),
          const SizedBox(height: 10),
          if (thinking)
            Ambient(
              seconds: 2,
              builder: (context, turn, _) => CustomPaint(
                size: const Size(double.infinity, 118),
                painter: _Shorthand(turn),
              ),
            )
          else ...[
            Reveal(
              answer,
              style: type(
                21,
                book: true,
                color: const Color(0xff2b1d14),
                height: 1.42,
              ),
            ),
            const SizedBox(height: 14),
            Text(
              source,
              style: type(13, color: const Color(0xff7b5b41), height: 1.3),
            ),
          ],
        ],
      ),
    ),
  );
}

class _Shorthand extends CustomPainter {
  const _Shorthand(this.turn);
  final double turn;
  @override
  void paint(Canvas canvas, Size size) {
    var n = 0;
    final total = 30 * turn * 1.15;
    for (var y = 18.0; y < size.height; y += 36) {
      for (var x = 4.0; x < size.width - 26; x += 32) {
        n++;
        final on = (total - n).clamp(0.0, 1.0);
        if (on == 0) continue;
        final a = scatter(n), b = scatter(n + 50), c = scatter(n + 99);
        final path = Path()
          ..moveTo(x, y + a * 8)
          ..cubicTo(
            x + 6 + a * 8,
            y - 14 + b * 12,
            x + 10 + c * 8,
            y + 16 - a * 10,
            x + 18 + b * 6,
            y - 8 + c * 16,
          );
        final m = path.computeMetrics().first;
        canvas.drawPath(
          m.extractPath(0, m.length * on),
          linePaint(const Color(0xff33241a), 1.4 + c),
        );
      }
    }
  }

  @override
  bool shouldRepaint(_Shorthand old) => true;
}
