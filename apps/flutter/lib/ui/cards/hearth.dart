import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../domain/quotation.dart';
import '../haptics.dart';
import '../motion.dart';
import '../typography.dart';
import 'models.dart';
import 'recap.dart';
import 'shell.dart';
import 'world_paint.dart';

class Hearth extends StatelessWidget {
  const Hearth({
    required this.question,
    required this.voices,
    required this.speaking,
    required this.words,
    required this.quoted,
    required this.source,
    required this.lean,
    required this.choose,
    super.key,
  });
  final String question, words, source, lean;
  final List<Fields> voices;
  final int speaking;
  final bool quoted;
  final ValueChanged<int> choose;

  static const high = 336.0;

  @override
  Widget build(BuildContext context) {
    final now = voices[speaking.clamp(0, voices.length - 1)];
    final won = voices.indexWhere((v) => v.text('id') == lean);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        LayoutBuilder(
          builder: (context, box) => GestureDetector(
            behavior: HitTestBehavior.opaque,
            onTapUp: (d) {
              Haptics.selection();
              choose(
                (d.localPosition.dx / box.maxWidth * voices.length)
                    .floor()
                    .clamp(0, voices.length - 1),
              );
            },
            child: TweenAnimationBuilder<double>(
              tween: Tween(end: speaking.toDouble()),
              duration: motion(context, 900),
              curve: Curves.easeInOutCubic,
              builder: (context, at, _) => TweenAnimationBuilder<double>(
                tween: Tween(end: won < 0 ? 0 : won - 1),
                duration: motion(context, 1100),
                curve: Curves.easeOutBack,
                builder: (context, tilt, _) => Ambient(
                  seconds: 6,
                  builder: (context, turn, _) => CustomPaint(
                    size: Size(box.maxWidth, high),
                    painter: _Room(voices, at, tilt, won, turn, question),
                  ),
                ),
              ),
            ),
          ),
        ),
        SizedBox(
          height: 226,
          child: Column(
            key: ValueKey('$speaking$words'),
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text(
                now.text('name'),
                style: type(
                  14.5,
                  weight: FontWeight.w700,
                  color: Color.lerp(
                    Color(now.whole('color')),
                    Colors.white,
                    .3,
                  )!,
                ),
              ),
              const SizedBox(height: 5),
              Reveal(
                quoted
                    ? quotedIn(
                        Localizations.localeOf(context).languageCode,
                        words,
                      )
                    : words,
                style: type(
                  words.length > 120 ? 20 : 23,
                  book: true,
                  weight: FontWeight.w500,
                  height: 1.32,
                ),
              ),
              const SizedBox(height: 8),
              Text(source, style: type(13, color: cardQuiet, height: 1.35)),
            ],
          ),
        ),
      ],
    );
  }
}

class _Room extends CustomPainter {
  const _Room(
    this.voices,
    this.at,
    this.tilt,
    this.won,
    this.turn,
    this.question,
  );
  final List<Fields> voices;
  final double at, tilt, turn;
  final int won;
  final String question;

  @override
  void paint(Canvas canvas, Size size) {
    final w = size.width, h = size.height;
    final fire = Offset(w / 2, h - 38);
    final flick = 1 + .05 * wave(turn * 4) + .03 * wave(turn * 9);
    canvas.drawCircle(
      fire - const Offset(0, 30),
      210 * flick,
      Paint()
        ..shader =
            const RadialGradient(
              colors: [Color(0x8cff9a4a), Color(0x33d2562a), Color(0x00000000)],
              stops: [0, .45, 1],
            ).createShader(
              Rect.fromCircle(
                center: fire - const Offset(0, 30),
                radius: 210 * flick,
              ),
            ),
    );
    putWords(
      canvas,
      question,
      Offset(w / 2, 42),
      size: 27,
      book: true,
      side: 0,
      width: w - 24,
    );
    for (final (i, v) in voices.indexed) {
      final near = (1 - (at - i).abs()).clamp(0.0, 1.0);
      final x = w * (.17 + .33 * i);
      final y = h - (i == 1 ? 104.0 : 68.0) + 2 * wave(turn, i * .3);
      final color = Color(v.whole('color'));
      final body = Color.lerp(
        const Color(0xff1d1213),
        Color.lerp(color, Colors.black, .35),
        .35 + .65 * near,
      )!;
      canvas.save();
      canvas.translate(x, y + 38);
      canvas.scale(1.2);
      canvas.translate(-x, -y - 38);
      if (near > 0) {
        canvas.drawOval(
          Rect.fromCenter(center: Offset(x, y - 36), width: 120, height: 150),
          glowPaint(color.withValues(alpha: .42 * near), 28),
        );
      }
      canvas.drawRRect(
        RRect.fromRectAndCorners(
          Rect.fromLTWH(x - 42, y - 74, 84, 112),
          topLeft: const Radius.circular(36),
          topRight: const Radius.circular(36),
          bottomLeft: const Radius.circular(12),
          bottomRight: const Radius.circular(12),
        ),
        Paint()..color = Color.lerp(const Color(0xff170d0c), body, .22)!,
      );
      final toward = i == 0 ? 1.0 : (i == 2 ? -1.0 : 0.0);
      final figure = Path()
        ..moveTo(x - 31, y + 38)
        ..cubicTo(x - 34, y - 8, x - 22, y - 24, x, y - 26)
        ..cubicTo(x + 22, y - 24, x + 34, y - 8, x + 31, y + 38)
        ..close();
      canvas.drawPath(figure, Paint()..color = body);
      final head = Offset(x + toward * 3, y - 44 - near * 3);
      canvas.drawOval(
        Rect.fromCenter(center: head, width: 30, height: 36),
        Paint()..color = body,
      );
      final kind = v.text('look');
      if (kind == 'hat') {
        canvas.drawOval(
          Rect.fromCenter(
            center: head - const Offset(0, 12),
            width: 54,
            height: 9,
          ),
          Paint()..color = body,
        );
        canvas.drawRRect(
          RRect.fromRectAndRadius(
            Rect.fromLTWH(head.dx - 15, head.dy - 33, 30, 21),
            const Radius.circular(7),
          ),
          Paint()..color = body,
        );
      } else if (kind == 'ruff') {
        canvas.drawOval(
          Rect.fromCenter(
            center: head + const Offset(0, 19),
            width: 50,
            height: 13,
          ),
          Paint()..color = Color.lerp(body, Colors.white, .5)!,
        );
        canvas.drawPath(
          Path()
            ..moveTo(head.dx - 8, head.dy + 12)
            ..lineTo(head.dx, head.dy + 28)
            ..lineTo(head.dx + 8, head.dy + 12)
            ..close(),
          Paint()..color = body,
        );
      } else {
        canvas.drawRRect(
          RRect.fromRectAndRadius(
            Rect.fromLTWH(head.dx - 17, head.dy - 21, 34, 20),
            const Radius.circular(6),
          ),
          Paint()..color = body,
        );
        canvas.drawLine(
          head + const Offset(-2, -9),
          head + const Offset(9, -13),
          linePaint(Color.lerp(body, Colors.white, .45)!, 1.4),
        );
      }
      final rim = linePaint(
        Color.fromRGBO(255, 190, 120, .25 + .65 * near),
        1.8,
      );
      final side = toward == 0 ? 0.0 : toward;
      canvas.drawArc(
        Rect.fromCenter(center: head, width: 30, height: 36),
        side >= 0 ? -.2 : math.pi * .55,
        1.5,
        false,
        rim,
      );
      putWords(
        canvas,
        v.text('short'),
        Offset(x, i == 1 ? y - 88 : y + 52),
        side: 0,
        weight: FontWeight.w600,
        lifted: true,
        color: Color.lerp(cardQuiet, Colors.white, near)!,
      );
      if (won == i) {
        final p = Offset(x, y - (i == 1 ? 112 : 92));
        canvas.drawCircle(p, 13, glowPaint(const Color(0xffffb35c), 9));
        _flame(canvas, p + const Offset(0, 10), 24 * flick, 0);
      }
      canvas.restore();
    }
    for (final a in [-.32, .3]) {
      canvas.save();
      canvas.translate(fire.dx, fire.dy + 8);
      canvas.rotate(a);
      canvas.drawRRect(
        RRect.fromRectAndRadius(
          Rect.fromCenter(center: Offset.zero, width: 62, height: 12),
          const Radius.circular(6),
        ),
        Paint()..color = const Color(0xff4c2a1a),
      );
      canvas.restore();
    }
    for (final (i, x) in <double>[-15, 14, 0].indexed) {
      _flame(
        canvas,
        fire + Offset(x, 6),
        (i == 2 ? 66 : 42) * (1 + .1 * wave(turn * 5, i * .3)),
        tilt * 34 + 5 * wave(turn * 3, i * .2),
      );
    }
    for (var i = 0; i < 14; i++) {
      final t = (turn * 1.5 + scatter(i)) % 1;
      canvas.drawCircle(
        fire +
            Offset(
              (scatter(i + 4) - .5) * 50 +
                  tilt * 70 * t +
                  9 * wave(turn * 2, t),
              -20 - 170 * t,
            ),
        1.5,
        Paint()..color = Color.fromRGBO(255, 190, 110, .8 * (1 - t)),
      );
    }
  }

  void _flame(Canvas canvas, Offset foot, double tall, double lean) {
    for (final (k, color) in const [
      (1.0, Color(0xffef6a26)),
      (.68, Color(0xffffb347)),
      (.38, Color(0xfffff3c8)),
    ]) {
      final t = tall * k, wide = tall * .3 * k;
      canvas.drawPath(
        Path()
          ..moveTo(foot.dx, foot.dy)
          ..cubicTo(
            foot.dx - wide * 1.5,
            foot.dy - t * .2,
            foot.dx - wide * .5 + lean * .4,
            foot.dy - t * .6,
            foot.dx + lean * k,
            foot.dy - t,
          )
          ..cubicTo(
            foot.dx + wide * .7 + lean * .4,
            foot.dy - t * .6,
            foot.dx + wide * 1.5,
            foot.dy - t * .2,
            foot.dx,
            foot.dy,
          ),
        Paint()..color = color,
      );
    }
  }

  @override
  bool shouldRepaint(_Room old) => true;
}
