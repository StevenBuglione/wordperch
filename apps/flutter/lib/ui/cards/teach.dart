import 'package:material_ui/material_ui.dart';

import '../typography.dart';
import 'mind_kit.dart';
import 'models.dart';
import 'recap.dart';
import 'shell.dart';

class TeachBack extends StatelessWidget {
  const TeachBack({
    required this.ideas,
    required this.said,
    required this.asked,
    required this.mood,
    required this.open,
    super.key,
  });
  final List<Fields> ideas;
  final String said, asked, mood;
  final ValueChanged<int> open;

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) {
      final map = Size(box.maxWidth, box.maxHeight * .5);
      Offset spot(Fields f) =>
          Offset(f.number('x') * map.width, f.number('y') * map.height);
      return Column(
        children: [
          SizedBox(
            height: map.height,
            width: map.width,
            child: Stack(
              clipBehavior: Clip.none,
              children: [
                Positioned.fill(
                  child: Follow(
                    ideas.fold(0, (a, f) => a + f.number('held')),
                    ms: 1300,
                    (context, _) => Ambient(
                      seconds: 5,
                      builder: (context, turn, _) =>
                          CustomPaint(painter: _Links(ideas, spot, turn)),
                    ),
                  ),
                ),
                for (final (i, f) in ideas.indexed)
                  Positioned(
                    left: (spot(f).dx - 62).clamp(6, map.width - 130),
                    top: spot(f).dy - 27,
                    width: 124,
                    height: 54,
                    child: _idea(context, f, i),
                  ),
              ],
            ),
          ),
          Expanded(
            child: Padding(
              padding: const EdgeInsets.fromLTRB(22, 0, 22, 0),
              child: Row(
                crossAxisAlignment: CrossAxisAlignment.start,
                spacing: 16,
                children: [
                  SizedBox(
                    width: 92,
                    height: 104,
                    child: Follow(
                      mood == 'got' ? 1 : 0,
                      (context, glad) => Follow(
                        mood == 'puzzled' ? 1 : 0,
                        (context, lost) => Ambient(
                          seconds: 4,
                          builder: (context, turn, _) =>
                              CustomPaint(painter: _Listener(turn, glad, lost)),
                        ),
                      ),
                    ),
                  ),
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      spacing: 12,
                      children: [
                        const SizedBox(height: 4),
                        if (asked.isNotEmpty)
                          Reveal(
                            asked,
                            key: ValueKey(asked),
                            style: type(
                              21,
                              book: true,
                              weight: FontWeight.w500,
                            ),
                          ),
                        if (said.isNotEmpty)
                          Entrance(
                            key: ValueKey(said),
                            child: Text(
                              'You said: $said',
                              style: type(15, color: cardQuiet, height: 1.36),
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
    },
  );

  Widget _idea(BuildContext context, Fields f, int i) => Follow(
    f.number('held'),
    ms: 1200,
    (context, held) => GestureDetector(
      onTap: () => open(i),
      child: Container(
        alignment: Alignment.center,
        padding: const EdgeInsets.symmetric(horizontal: 9),
        decoration: BoxDecoration(
          borderRadius: BorderRadius.circular(27),
          color: Color.lerp(
            const Color(0xf0151a17),
            const Color(0xff8fdc9f),
            held.clamp(0, 1),
          ),
          border: Border.all(
            color: Color.lerp(
              const Color(0x66ffffff),
              const Color(0xffe0ffd9),
              held.clamp(0, 1),
            )!,
            width: 1.3,
          ),
          boxShadow: [
            BoxShadow(
              color: Color.fromRGBO(130, 240, 160, held.clamp(0, 1) * .45),
              blurRadius: 24,
            ),
          ],
        ),
        child: Text(
          held < .5 && f.text('page').isNotEmpty && f.flag('gap')
              ? '${f.text('name')}\n${f.text('page')}'
              : f.text('name'),
          textAlign: TextAlign.center,
          style: type(
            14,
            weight: FontWeight.w600,
            color: held > .5 ? const Color(0xff0c2413) : Colors.white,
            height: 1.18,
          ),
        ),
      ),
    ),
  );
}

class _Links extends CustomPainter {
  _Links(this.ideas, this.spot, this.turn);
  final List<Fields> ideas;
  final Offset Function(Fields) spot;
  final double turn;
  @override
  void paint(Canvas canvas, Size size) {
    for (final f in ideas) {
      for (final id in f.words('to')) {
        final g = ideas.where((k) => k.text('id') == id).firstOrNull;
        if (g == null) continue;
        final a = spot(f), b = spot(g);
        final lit = f.number('held') > 0 && g.number('held') > 0;
        canvas.drawLine(
          a,
          b,
          Paint()
            ..strokeWidth = lit ? 3 : 1.2
            ..color = lit ? const Color(0xff8fdc9f) : const Color(0x3dffffff),
        );
        if (lit) {
          canvas.drawCircle(
            Offset.lerp(a, b, turn)!,
            5,
            glowPaint(Colors.white, 3),
          );
        }
      }
    }
  }

  @override
  bool shouldRepaint(_Links old) => true;
}

class _Listener extends CustomPainter {
  _Listener(this.turn, this.glad, this.lost);
  final double turn, glad, lost;
  @override
  void paint(Canvas canvas, Size size) {
    final c = Offset(
      size.width / 2,
      size.height / 2 + 3 * wave(turn) - 7 * glad * wave(turn * 2).abs(),
    );
    final r = size.width * .43;
    canvas.drawCircle(c, r + 6, glowPaint(const Color(0xffffc873), 20, .5));
    canvas.save();
    canvas.translate(c.dx, c.dy);
    canvas.rotate(.2 * lost + .04 * wave(turn));
    final face = Rect.fromCircle(center: Offset.zero, radius: r);
    canvas.drawOval(
      face,
      Paint()
        ..shader = const RadialGradient(
          center: Alignment(-.35, -.5),
          radius: 1.1,
          colors: [Color(0xfffff0c9), Color(0xffffc65c), Color(0xffd98324)],
        ).createShader(face),
    );
    final ink = Paint()
      ..color = const Color(0xff3b200a)
      ..strokeWidth = 3.4
      ..strokeCap = StrokeCap.round
      ..style = PaintingStyle.stroke;
    final blink = turn > .93 ? .1 : 1.0;
    for (final side in [-1.0, 1.0]) {
      canvas.drawOval(
        Rect.fromCenter(
          center: Offset(side * r * .34, -r * .08 - lost * 3),
          width: r * .19,
          height: r * .3 * blink * (1 - glad * .45),
        ),
        Paint()..color = const Color(0xff3b200a),
      );
      canvas.drawLine(
        Offset(side * r * .18, -r * .42 - (side > 0 ? lost * 7 : 0) - glad * 4),
        Offset(
          side * r * .5,
          -r * .4 - (side > 0 ? lost * 10 : -lost * 2) - glad * 4,
        ),
        ink..strokeWidth = 2.8,
      );
    }
    final smile = 5 + 11 * glad - 9 * lost;
    canvas.drawPath(
      Path()
        ..moveTo(-r * .26, r * .34)
        ..quadraticBezierTo(0, r * .34 + smile, r * .26, r * .34 - lost * 3),
      ink..strokeWidth = 3.4,
    );
    canvas.restore();
    if (lost > .4) {
      drawWords(
        canvas,
        '?',
        Offset(size.width - 6, 10 + 3 * wave(turn)),
        type(
          25,
          book: true,
          weight: FontWeight.w600,
          color: Color.fromRGBO(255, 216, 140, lost),
        ),
      );
    }
  }

  @override
  bool shouldRepaint(_Listener old) => true;
}
