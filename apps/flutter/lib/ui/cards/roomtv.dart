import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../haptics.dart';
import '../motion.dart';
import '../scene/scene_view.dart';
import '../typography.dart';
import 'models.dart';
import 'recap.dart';
import 'shell.dart';
import 'world_paint.dart';

class RoomTv extends StatelessWidget {
  const RoomTv({
    required this.place,
    required this.scene,
    required this.question,
    required this.later,
    required this.places,
    required this.guests,
    required this.mine,
    required this.shown,
    required this.pick,
    required this.show,
    super.key,
  });
  final String place, question, later;
  final Object? scene;
  final List<Fields> places, guests;
  final int mine;
  final bool shown;
  final ValueChanged<int> pick;
  final VoidCallback show;

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      AspectRatio(
        aspectRatio: 1.22,
        child: LayoutBuilder(
          builder: (context, box) => Stack(
            fit: StackFit.expand,
            children: [
              Positioned.fromRect(
                rect: _LivingRoom.screen(box.maxWidth),
                child: DecoratedBox(
                  decoration: const BoxDecoration(
                    boxShadow: [
                      BoxShadow(color: Color(0x665fa8e8), blurRadius: 40),
                    ],
                  ),
                  child: ClipRRect(
                    borderRadius: BorderRadius.circular(6),
                    child: SceneView(scene, step: shown ? 1 : 0),
                  ),
                ),
              ),
              TweenAnimationBuilder<double>(
                tween: Tween(end: shown ? 1 : 0),
                duration: motion(context, 1800),
                curve: Curves.easeInOutCubic,
                builder: (context, open, _) => Ambient(
                  seconds: 14,
                  builder: (context, turn, _) => CustomPaint(
                    painter: _LivingRoom(
                      place,
                      places,
                      guests,
                      mine,
                      open,
                      turn,
                    ),
                  ),
                ),
              ),
            ],
          ),
        ),
      ),
      const SizedBox(height: 6),
      Text(
        !shown
            ? 'Only you can see this'
            : {mine, for (final g in guests.skip(1)) g.whole('pick')}.length > 1
            ? 'You don’t agree'
            : 'You all agree',
        style: type(24, weight: FontWeight.w700, tracking: -.5, height: 1.2),
      ),
      const SizedBox(height: 4),
      Text(
        shown
            ? later
            : '$question It stays secret until you turn it over on the TV.',
        style: type(15.5, color: const Color(0xffcfd6de), height: 1.4),
      ),
      const SizedBox(height: 14),
      SizedBox(
        height: 96,
        child: Row(
          spacing: 10,
          children: [
            for (final (i, p) in places.indexed)
              Expanded(
                child: Semantics(
                  button: true,
                  selected: i == mine,
                  child: GestureDetector(
                    onTap: () {
                      Haptics.selection();
                      pick(i);
                    },
                    child: AnimatedContainer(
                      duration: motion(context, 260),
                      curve: curve,
                      transform: Matrix4.translationValues(
                        0,
                        i == mine ? -4 : 0,
                        0,
                      ),
                      padding: const EdgeInsets.all(13),
                      decoration: BoxDecoration(
                        borderRadius: BorderRadius.circular(20),
                        color: i == mine
                            ? const Color(0xffe8f3ff)
                            : const Color(0x1fffffff),
                      ),
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        mainAxisAlignment: MainAxisAlignment.end,
                        children: [
                          Text(
                            p.text('name'),
                            style: type(
                              15,
                              weight: FontWeight.w700,
                              color: i == mine
                                  ? const Color(0xff0d2236)
                                  : Colors.white,
                              height: 1.15,
                            ),
                          ),
                          Text(
                            p.text('why'),
                            style: type(
                              12.5,
                              color: i == mine
                                  ? const Color(0xff3f566d)
                                  : cardQuiet,
                              height: 1.2,
                            ),
                          ),
                        ],
                      ),
                    ),
                  ),
                ),
              ),
          ],
        ),
      ),
      const SizedBox(height: 14),
      BigButton(
        shown ? 'Hide them again' : 'Turn them over on the TV',
        show,
        quiet: shown,
      ),
    ],
  );
}

class _LivingRoom extends CustomPainter {
  static Rect screen(double w) => Rect.fromLTWH(4, 2, w - 8, (w - 8) * 9 / 16);
  const _LivingRoom(
    this.place,
    this.places,
    this.guests,
    this.mine,
    this.open,
    this.turn,
  );
  final String place;
  final List<Fields> places, guests;
  final int mine;
  final double open, turn;

  @override
  void paint(Canvas canvas, Size size) {
    final w = size.width, h = size.height;
    final tv = screen(w);
    canvas.drawRRect(
      RRect.fromRectAndRadius(tv.inflate(2), const Radius.circular(8)),
      linePaint(const Color(0xff050608), 4),
    );
    _pins(canvas, tv);
    final floor = tv.bottom + 30;
    canvas.drawOval(
      Rect.fromCenter(
        center: Offset(w / 2, floor + 16),
        width: w * .9,
        height: 60,
      ),
      glowPaint(const Color(0x445fa8e8), 24),
    );
    final sofa = Paint()..color = const Color(0xff101a26);
    canvas.drawRRect(
      RRect.fromRectAndCorners(
        Rect.fromLTRB(w * .06, h - 42, w * .94, h + 6),
        topLeft: const Radius.circular(24),
        topRight: const Radius.circular(24),
      ),
      sofa,
    );
    for (final (i, g) in guests.indexed) {
      final p = Offset(
        w * (.24 + i * .26),
        h - 48 + 1.5 * wave(turn * 2, i * .3),
      );
      canvas.drawPath(
        Path()
          ..moveTo(p.dx - 27, h - 30)
          ..cubicTo(p.dx - 26, p.dy + 4, p.dx - 12, p.dy + 2, p.dx, p.dy)
          ..cubicTo(p.dx + 12, p.dy + 2, p.dx + 26, p.dy + 4, p.dx + 27, h - 30)
          ..close(),
        Paint()..color = const Color(0xff2b415a),
      );
      final head = p - const Offset(0, 11);
      canvas.drawCircle(head, 14, Paint()..color = const Color(0xff3a5673));
      canvas.drawArc(
        Rect.fromCircle(center: head, radius: 14),
        math.pi * 1.1,
        math.pi * .8,
        false,
        linePaint(Color(g.whole('color')), 2.2),
      );
      final flight = smooth(open * 1.5 - i * .22);
      if (flight >= 1) continue;
      final to = _pin(tv, i == 0 ? mine : g.whole('pick'), i);
      final from = Offset(p.dx + 23, h - 44);
      final at =
          Offset.lerp(from, to, flight)! -
          Offset(0, 40 * math.sin(flight * math.pi));
      canvas.save();
      canvas.translate(at.dx, at.dy);
      canvas.rotate(flight * math.pi * 2);
      final card = RRect.fromRectAndRadius(
        Rect.fromCenter(center: Offset.zero, width: 17, height: 24),
        const Radius.circular(3.5),
      );
      canvas.drawRRect(card, glowPaint(Color(g.whole('color')), 6));
      canvas.drawRRect(card, Paint()..color = Color(g.whole('color')));
      canvas.restore();
    }
    canvas.drawRRect(
      RRect.fromRectAndCorners(
        Rect.fromLTRB(w * .02, h - 22, w * .98, h + 8),
        topLeft: const Radius.circular(18),
        topRight: const Radius.circular(18),
      ),
      Paint()..color = const Color(0xff0b131d),
    );
  }

  Offset _pin(Rect tv, int place, int seat) {
    final p = places[place.clamp(0, places.length - 1)];
    return Offset(
      tv.left + tv.width * p.number('x') + (seat - 1) * 21,
      tv.top + tv.height * p.number('y') - 15,
    );
  }

  void _pins(Canvas canvas, Rect tv) {
    final w = tv.width, h = tv.height;
    for (final p in places) {
      final at = Offset(
        tv.left + w * p.number('x'),
        tv.top + h * p.number('y'),
      );
      canvas.drawCircle(
        at,
        4 + 7 * ((turn * 5) % 1),
        linePaint(Color.fromRGBO(255, 120, 100, 1 - (turn * 5) % 1), 1.4),
      );
      canvas.drawCircle(at, 3.4, Paint()..color = const Color(0xffff6a55));
      putWords(
        canvas,
        p.text('name'),
        at + const Offset(0, 15),
        size: 12,
        side: 0,
        weight: FontWeight.w600,
        lifted: true,
      );
    }
    for (final (i, g) in guests.indexed) {
      final land = smooth(open * 1.5 - i * .22);
      if (land < 1) continue;
      final at = _pin(tv, i == 0 ? mine : g.whole('pick'), i);
      canvas.drawCircle(at, 10, Paint()..color = Color(g.whole('color')));
      putWords(
        canvas,
        g.text('letter'),
        at,
        size: 12,
        side: 0,
        weight: FontWeight.w700,
        color: const Color(0xff0c1624),
      );
    }
    putWords(
      canvas,
      place,
      tv.topLeft + const Offset(12, 16),
      size: 12.5,
      weight: FontWeight.w600,
      lifted: true,
    );
  }

  @override
  bool shouldRepaint(_LivingRoom old) => true;
}
