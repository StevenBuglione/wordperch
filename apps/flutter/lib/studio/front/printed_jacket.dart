import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import 'books.dart';

const _grounds = [
  (Color(0xff1f3a4d), Color(0xffe8b35a), Color(0xfff4ead6)),
  (Color(0xffb8442f), Color(0xfff2d9b1), Color(0xfffff6e6)),
  (Color(0xffe6dcc4), Color(0xff3e6257), Color(0xff20302b)),
  (Color(0xff2f4a35), Color(0xffd98e4a), Color(0xfff0ead8)),
  (Color(0xff44284e), Color(0xffe39aa0), Color(0xfff8e9ea)),
  (Color(0xffd9a441), Color(0xff7a2e24), Color(0xff2a1712)),
  (Color(0xff8fb0bd), Color(0xff22384a), Color(0xff14232e)),
];

void printedJacket(Canvas c, Size s, FrontBook book) {
  final seed = book.title.codeUnits.fold(7, (sum, unit) => sum * 31 + unit);
  final dice = math.Random(seed & 0xffffff);
  final (ground, mark, ink) = _grounds[dice.nextInt(_grounds.length)];
  c.drawRect(Offset.zero & s, Paint()..color = ground);
  _scene(c, s, mark, dice);
  _words(c, s, book.title, 54, 54, ink, FontWeight.w600);
  _words(c, s, book.author, 25, s.height - 70, ink, FontWeight.w400);
}

void _scene(Canvas c, Size s, Color mark, math.Random dice) {
  final paint = Paint()..color = mark;
  final middle = Offset(s.width * (.3 + dice.nextDouble() * .4), s.height * .6);
  c.save();
  c.clipRect(Rect.fromLTRB(0, s.height * .4, s.width, s.height * .85));
  switch (dice.nextInt(4)) {
    case 0:
      c.drawCircle(middle, s.width * .24, paint);
      for (var i = 0; i < 4; i++) {
        final top = s.height * (.66 + i * .05);
        c.drawRect(Rect.fromLTWH(0, top, s.width, 9), paint);
      }
    case 1:
      for (var i = 0; i < 7; i++) {
        final tall = s.height * (.1 + dice.nextDouble() * .3);
        c.drawRect(
          Rect.fromLTWH(i * s.width / 7, s.height * .85 - tall, 46, tall),
          paint..color = mark.withValues(alpha: .55 + i % 3 * .2),
        );
      }
    case 2:
      for (var i = 0; i < 3; i++) {
        final peak = Offset(
          s.width * (.2 + i * .3),
          s.height * (.46 + i * .07),
        );
        c.drawPath(
          Path()
            ..moveTo(peak.dx, peak.dy)
            ..lineTo(peak.dx + 230, s.height * .86)
            ..lineTo(peak.dx - 230, s.height * .86)
            ..close(),
          paint..color = mark.withValues(alpha: .5 + i * .24),
        );
      }
    default:
      paint
        ..style = PaintingStyle.stroke
        ..strokeWidth = 11;
      for (var i = 1; i < 8; i++) {
        c.drawCircle(middle, i * 32, paint);
      }
  }
  c.restore();
}

void _words(
  Canvas c,
  Size s,
  String words,
  double size,
  double top,
  Color ink,
  FontWeight weight,
) {
  final painter = TextPainter(
    text: TextSpan(
      text: words,
      style: TextStyle(
        fontFamily: 'Newsreader',
        fontSize: size,
        height: 1.04,
        fontWeight: weight,
        color: ink,
      ),
    ),
    textDirection: TextDirection.ltr,
  )..layout(maxWidth: s.width - 64);
  painter.paint(c, Offset(32, top));
  painter.dispose();
}
