import 'package:flutter/gestures.dart';
import 'package:material_ui/material_ui.dart';

import '../haptics.dart';
import '../motion.dart';
import '../typography.dart';
import 'recap.dart';
import 'shell.dart';
import 'world_paint.dart';

class NoteLock extends StatelessWidget {
  const NoteLock({
    required this.from,
    required this.page,
    required this.theirs,
    required this.mine,
    required this.total,
    required this.note,
    required this.passage,
    required this.move,
    super.key,
  });
  final String from, note, passage;
  final int page, theirs, mine, total;
  final ValueChanged<int> move;

  @override
  Widget build(BuildContext context) {
    final open = mine >= page && theirs >= page;
    final left = page - mine;
    return CardShell(
      title: '$from left you a note',
      detail: open
          ? 'You’ve both read page $page now'
          : 'It opens on page $page. ${left == 1 ? 'One page' : '$left pages'} to go',
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          LayoutBuilder(
            builder: (context, box) {
              void slide(double x) {
                final next = (x / box.maxWidth * total).round().clamp(1, total);
                if (next == mine) return;
                if (next >= page && mine < page) {
                  Haptics.commit();
                } else {
                  Haptics.select();
                }
                move(next);
              }

              return GestureDetector(
                behavior: HitTestBehavior.opaque,
                dragStartBehavior: DragStartBehavior.down,
                onTapDown: (d) => slide(d.localPosition.dx),
                onHorizontalDragUpdate: (d) => slide(d.localPosition.dx),
                child: TweenAnimationBuilder<double>(
                  tween: Tween(end: mine.toDouble()),
                  duration: motion(context, 260),
                  builder: (context, at, _) => TweenAnimationBuilder<double>(
                    tween: Tween(end: open ? 1 : 0),
                    duration: motion(context, 900),
                    curve: Curves.easeInOutCubic,
                    builder: (context, lift, _) => Ambient(
                      seconds: 5,
                      builder: (context, turn, _) => CustomPaint(
                        size: Size(box.maxWidth, 176),
                        painter: _Path(
                          at / total,
                          theirs / total,
                          page / total,
                          lift,
                          turn,
                          from,
                        ),
                      ),
                    ),
                  ),
                ),
              );
            },
          ),
          AnimatedSwitcher(
            duration: motion(context, 500),
            child: open
                ? Column(
                    key: const ValueKey('open'),
                    crossAxisAlignment: CrossAxisAlignment.start,
                    spacing: 8,
                    children: [
                      Text(
                        passage,
                        style: type(
                          15.5,
                          book: true,
                          color: const Color(0xffb7c2cd),
                          height: 1.4,
                        ),
                      ),
                      Reveal(
                        note,
                        style: type(
                          21,
                          book: true,
                          weight: FontWeight.w500,
                          height: 1.35,
                        ),
                      ),
                    ],
                  )
                : Text(
                    'Slide your bookmark along to try it.',
                    key: const ValueKey('shut'),
                    style: type(15, color: cardQuiet),
                  ),
          ),
        ],
      ),
    );
  }
}

class _Path extends CustomPainter {
  const _Path(this.me, this.them, this.note, this.lift, this.turn, this.from);
  final double me, them, note, lift, turn;
  final String from;

  @override
  void paint(Canvas canvas, Size size) {
    final w = size.width;
    final trail = Path()
      ..moveTo(4, 132)
      ..cubicTo(w * .3, 96, w * .5, 158, w * .68, 126)
      ..cubicTo(w * .82, 102, w * .9, 112, w - 4, 104);
    final m = trail.computeMetrics().first;
    Offset at(double t) =>
        m.getTangentForOffset(m.length * t.clamp(0.0, 1.0))!.position;
    canvas.drawPath(trail, linePaint(const Color(0x33ffffff), 4));
    canvas.drawPath(
      m.extractPath(0, m.length * me),
      linePaint(const Color(0xffffc27a), 4.5),
    );
    final spot = at(note) - const Offset(0, 62);
    canvas.drawLine(
      at(note),
      spot + const Offset(0, 24),
      linePaint(const Color(0x44ffffff), 1.6),
    );
    canvas.drawCircle(
      spot,
      40 + 12 * lift,
      glowPaint(Color.fromRGBO(255, 210, 140, .22 + .4 * lift), 20),
    );
    final box = Rect.fromCenter(
      center: spot + Offset(0, 1.6 * wave(turn)),
      width: 74,
      height: 48,
    );
    if (lift > 0) {
      canvas.drawRRect(
        RRect.fromRectAndRadius(
          Rect.fromLTWH(box.left + 7, box.top + 5 - 28 * lift, 60, 40),
          const Radius.circular(3),
        ),
        Paint()..color = Colors.white,
      );
    }
    canvas.drawRRect(
      RRect.fromRectAndRadius(box, const Radius.circular(5)),
      Paint()..color = const Color(0xffecd9b8),
    );
    canvas.drawPath(
      Path()
        ..moveTo(box.left, box.bottom - 2)
        ..lineTo(box.center.dx, box.top + 24)
        ..lineTo(box.right, box.bottom - 2),
      linePaint(const Color(0xffbb9f72), 1.2),
    );
    final tip = mixed(box.top + 29, box.top - 23, lift);
    canvas.drawPath(
      Path()
        ..moveTo(box.left + 1, box.top + 2)
        ..lineTo(box.center.dx, tip)
        ..lineTo(box.right - 1, box.top + 2)
        ..close(),
      Paint()
        ..color = Color.lerp(
          const Color(0xffdcc398),
          const Color(0xffc9ac7c),
          lift,
        )!.withValues(alpha: lift > .5 ? .0 + (1 - lift) * 2 : 1),
    );
    if (lift < .4) {
      canvas.drawCircle(
        box.center + const Offset(0, 5),
        9,
        Paint()..color = const Color(0xffb8332c),
      );
    }
    final theirs = at(them);
    canvas.drawCircle(theirs, 13, Paint()..color = const Color(0xff7ec8ff));
    putWords(
      canvas,
      from.characters.first,
      theirs,
      size: 13.5,
      side: 0,
      weight: FontWeight.w700,
      color: const Color(0xff0c2234),
    );
    putWords(
      canvas,
      from,
      theirs + Offset(0, (theirs - at(me)).distance < 34 ? 43 : 25),
      side: 0,
      color: const Color(0xffbfe3ff),
      weight: FontWeight.w600,
    );
    final mine = at(me);
    canvas.drawCircle(mine, 21, glowPaint(const Color(0x88ffc27a), 9));
    canvas.drawCircle(mine, 14, Paint()..color = const Color(0xffffc27a));
    canvas.drawPath(
      Path()
        ..moveTo(mine.dx - 4.5, mine.dy - 7)
        ..lineTo(mine.dx + 4.5, mine.dy - 7)
        ..lineTo(mine.dx + 4.5, mine.dy + 7)
        ..lineTo(mine.dx, mine.dy + 3)
        ..lineTo(mine.dx - 4.5, mine.dy + 7)
        ..close(),
      Paint()..color = const Color(0xff3a2208),
    );
    putWords(
      canvas,
      'You',
      mine + const Offset(0, 27),
      side: 0,
      color: const Color(0xffffdfb3),
      weight: FontWeight.w600,
    );
  }

  @override
  bool shouldRepaint(_Path old) => true;
}
