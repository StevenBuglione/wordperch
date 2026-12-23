import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../haptics.dart';
import '../motion.dart';
import '../typography.dart';
import 'mind_kit.dart';
import 'models.dart';
import 'shell.dart';

class WeekTrial extends StatefulWidget {
  const WeekTrial({
    required this.advice,
    required this.source,
    required this.days,
    required this.found,
    required this.fill,
    super.key,
  });
  final String advice, source, found;
  final List<Fields> days;
  final void Function(int day, double level) fill;
  @override
  State<WeekTrial> createState() => _WeekTrialState();
}

class _WeekTrialState extends State<WeekTrial> {
  late final levels = [for (final d in widget.days) d.number('level')];
  int now = 0;

  @override
  void initState() {
    super.initState();
    now = levels.indexWhere((l) => l <= 0).clamp(0, levels.length - 1);
  }

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) {
      final jars = Size(box.maxWidth, math.min(430, box.maxHeight - 250));
      final full = levels.every((l) => l > 0);
      void pour(Offset p, {bool start = false}) {
        final day = (p.dx / jars.width * levels.length).floor().clamp(
          0,
          levels.length - 1,
        );
        final reach = levels.lastIndexWhere((l) => l > 0) + 1;
        if (start && day <= reach) now = day;
        final level = (1 - (p.dy - 24) / (jars.height - 66)).clamp(.04, 1.0);
        setState(() => levels[now] = level);
      }

      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Padding(
            padding: const EdgeInsets.fromLTRB(24, 18, 24, 0),
            child: Text(
              widget.advice,
              style: type(
                25,
                book: true,
                weight: FontWeight.w500,
                height: 1.24,
                optical: true,
              ),
            ),
          ),
          Padding(
            padding: const EdgeInsets.fromLTRB(24, 8, 24, 14),
            child: Text(widget.source, style: type(14, color: cardQuiet)),
          ),
          GestureDetector(
            behavior: HitTestBehavior.opaque,
            onPanDown: (d) {
              Haptics.press();
              pour(d.localPosition, start: true);
            },
            onPanUpdate: (d) => pour(d.localPosition),
            onPanEnd: (_) {
              Haptics.commit();
              widget.fill(now, levels[now]);
            },
            child: Ambient(
              seconds: 4,
              builder: (context, turn, _) => CustomPaint(
                size: jars,
                painter: _Jars(
                  levels,
                  [for (final d in widget.days) d.text('day')],
                  now,
                  turn,
                ),
              ),
            ),
          ),
          Expanded(
            child: Padding(
              padding: const EdgeInsets.fromLTRB(24, 12, 24, 0),
              child: AnimatedSwitcher(
                duration: motion(context, 420),
                child: Align(
                  key: ValueKey(full ? 'full' : '$now'),
                  alignment: Alignment.topLeft,
                  child: full
                      ? Text(
                          widget.found,
                          style: type(
                            19,
                            weight: FontWeight.w600,
                            height: 1.32,
                            tracking: -.2,
                          ),
                        )
                      : Text(
                          levels[now] > 0
                              ? widget.days[now].text('note')
                              : 'Drag up inside the glass to say how today went.',
                          style: type(
                            17,
                            color: const Color(0xffd6d1d5),
                            height: 1.36,
                          ),
                        ),
                ),
              ),
            ),
          ),
        ],
      );
    },
  );
}

class _Jars extends CustomPainter {
  _Jars(this.levels, this.names, this.now, this.turn);
  final List<double> levels;
  final List<String> names;
  final int now;
  final double turn;
  @override
  void paint(Canvas canvas, Size size) {
    final step = (size.width - 28) / levels.length;
    for (var i = 0; i < levels.length; i++) {
      final glass = Rect.fromLTRB(
        14 + step * i + 5,
        24,
        14 + step * (i + 1) - 5,
        size.height - 42,
      );
      final shape = RRect.fromRectAndCorners(
        glass,
        topLeft: const Radius.circular(9),
        topRight: const Radius.circular(9),
        bottomLeft: const Radius.circular(19),
        bottomRight: const Radius.circular(19),
      );
      final here = i == now;
      if (here) {
        canvas.drawRRect(shape, glowPaint(const Color(0xff7edcff), 17, .34));
      }
      canvas.drawRRect(shape, Paint()..color = const Color(0x1cffffff));
      canvas.save();
      canvas.clipRRect(shape);
      if (levels[i] > 0) {
        final y = glass.bottom - glass.height * levels[i];
        for (final (k, alpha) in [(0, .5), (1, 1.0)]) {
          final path = Path()..moveTo(glass.left, glass.bottom);
          for (var x = 0.0; x <= glass.width; x += 3) {
            path.lineTo(
              glass.left + x,
              y -
                  k * -5 +
                  math.sin(
                        x / glass.width * math.pi * 2 +
                            turn * math.pi * 2 * (k == 0 ? 1 : -1) +
                            i,
                      ) *
                      (here ? 5 : 3),
            );
          }
          path
            ..lineTo(glass.right, glass.bottom)
            ..close();
          canvas.drawPath(
            path,
            Paint()
              ..shader = LinearGradient(
                begin: Alignment.topCenter,
                end: Alignment.bottomCenter,
                colors: [
                  const Color(0xff9beaff).withValues(alpha: alpha),
                  const Color(0xff1a6fb0).withValues(alpha: alpha),
                ],
              ).createShader(glass),
          );
        }
        for (var b = 0; b < 4; b++) {
          final rise = (turn * (1 + b % 2) + b * .27 + i * .13) % 1;
          canvas.drawCircle(
            Offset(
              glass.left + glass.width * (.25 + b * .17),
              glass.bottom - (glass.bottom - y) * rise,
            ),
            1.4 + b % 3,
            Paint()..color = Color.fromRGBO(255, 255, 255, .5 * (1 - rise)),
          );
        }
      }
      canvas.drawRect(
        Rect.fromLTWH(glass.left + 5, glass.top, 4, glass.height),
        Paint()..color = const Color(0x2effffff),
      );
      canvas.restore();
      canvas.drawRRect(
        shape,
        Paint()
          ..style = PaintingStyle.stroke
          ..strokeWidth = here ? 2 : 1
          ..color = here ? Colors.white : const Color(0x50ffffff),
      );
      drawWords(
        canvas,
        names[i],
        Offset(glass.center.dx, size.height - 20),
        type(
          14,
          weight: here ? FontWeight.w700 : FontWeight.w500,
          color: here ? Colors.white : cardQuiet,
        ),
      );
    }
  }

  @override
  bool shouldRepaint(_Jars old) => true;
}
