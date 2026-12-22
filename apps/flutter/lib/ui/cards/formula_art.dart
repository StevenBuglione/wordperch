import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../typography.dart';
import 'formula.dart';

class FormulaArt extends CustomPainter {
  FormulaArt(this.term, this.result, this.marks, this.tone);
  final Term term;
  final String result;
  final Map<String, (String, Color)> marks;
  final Color tone;

  @override
  void paint(Canvas canvas, Size size) {
    Box whole(double font) => row([
      words(result, font, tone, slant: true),
      words('  =  ', font * .82, Colors.white),
      lay(term, font),
    ]);
    var box = whole(36);
    final fit = math.min(
      (size.width - 44) / box.width,
      size.height / (box.up + box.down),
    );
    if (fit < 1) box = whole(math.max(12, 36 * fit));
    box.paint(
      canvas,
      Offset(
        (size.width - box.width) / 2,
        size.height / 2 + (box.up - box.down) / 2,
      ),
    );
  }

  int rank(Term t) => switch (t) {
    Pair(sign: '+' || '-') => 1,
    Pair(sign: '*') => 2,
    Minus() => 2,
    Pair(sign: '/') => 4,
    Pair() => 3,
    _ => 5,
  };

  Box lay(Term t, double font) => switch (t) {
    Amount(:final value) => words(
      value == value.roundToDouble() ? '${value.round()}' : '$value',
      font,
      Colors.white,
    ),
    Name(:final id) => switch (marks[id]) {
      (final String symbol, final Color color) => words(
        symbol,
        font,
        color,
        slant: true,
      ),
      _ => words(id == 'pi' ? 'π' : id, font, Colors.white, slant: true),
    },
    Minus(:final a) => row([words('−', font, Colors.white), wrap(a, font, 2)]),
    Apply(name: 'sqrt', :final a) => root(lay(a, font * .92), font),
    Apply(:final name, :final a) => row([
      words(name == 'log' ? 'ln' : name, font, Colors.white),
      round(lay(a, font), font),
    ]),
    Pair(sign: '/', :final a, :final b) => stack(
      lay(a, font * .86),
      lay(b, font * .86),
      font,
    ),
    Pair(sign: '^', :final a, :final b) => raised(
      wrap(a, font, 5),
      lay(b, font * .64),
      font,
    ),
    Pair(sign: '*', :final a, :final b) => row([
      wrap(a, font, 2),
      words(' × ', font * .72, const Color(0xb3ffffff)),
      wrap(b, font, 3),
    ]),
    Pair(:final sign, :final a, :final b) => row([
      wrap(a, font, 1),
      words(sign == '-' ? ' − ' : ' + ', font, Colors.white),
      wrap(b, font, 2),
    ]),
  };

  Box wrap(Term t, double font, int least) =>
      rank(t) < least ? round(lay(t, font), font) : lay(t, font);

  Box words(String text, double font, Color color, {bool slant = false}) {
    final painter = TextPainter(
      text: TextSpan(
        text: text,
        style: type(
          font,
          book: true,
          weight: FontWeight.w500,
          color: color,
          height: 1,
        ).copyWith(fontStyle: slant ? FontStyle.italic : FontStyle.normal),
      ),
      textDirection: TextDirection.ltr,
    )..layout();
    return Box(
      painter.width,
      font * .5,
      font * .5,
      (canvas, at) => painter.paint(canvas, at - Offset(0, painter.height / 2)),
    );
  }

  Box row(List<Box> parts) => Box(
    parts.fold(0, (a, p) => a + p.width),
    parts.fold(0, (a, p) => math.max(a, p.up)),
    parts.fold(0, (a, p) => math.max(a, p.down)),
    (canvas, at) {
      var x = at.dx;
      for (final p in parts) {
        p.paint(canvas, Offset(x, at.dy));
        x += p.width;
      }
    },
  );

  Box round(Box inner, double font) {
    final tall = inner.up + inner.down;
    return Box(inner.width + font * .56, inner.up + 3, inner.down + 3, (
      canvas,
      at,
    ) {
      final middle = at.dy + (inner.down - inner.up) / 2;
      for (final (x, side) in [
        (at.dx + font * .2, -1.0),
        (at.dx + inner.width + font * .36, 1.0),
      ]) {
        canvas.drawPath(
          Path()
            ..moveTo(x, middle - tall / 2)
            ..quadraticBezierTo(
              x + side * font * .22,
              middle,
              x,
              middle + tall / 2,
            ),
          _line(font),
        );
      }
      inner.paint(canvas, at + Offset(font * .28, 0));
    });
  }

  Box stack(Box a, Box b, double font) {
    final wide = math.max(a.width, b.width) + font * .4;
    final gap = font * .16;
    return Box(wide + font * .16, a.up + a.down + gap, b.up + b.down + gap, (
      canvas,
      at,
    ) {
      final x = at.dx + font * .08;
      a.paint(canvas, Offset(x + (wide - a.width) / 2, at.dy - gap - a.down));
      b.paint(canvas, Offset(x + (wide - b.width) / 2, at.dy + gap + b.up));
      canvas.drawLine(Offset(x, at.dy), Offset(x + wide, at.dy), _line(font));
    });
  }

  Box root(Box inner, double font) => Box(
    inner.width + font * .72,
    inner.up + font * .16,
    inner.down + font * .06,
    (canvas, at) {
      final top = at.dy - inner.up - font * .1, low = at.dy + inner.down;
      canvas.drawPath(
        Path()
          ..moveTo(at.dx + font * .04, at.dy + font * .06)
          ..lineTo(at.dx + font * .16, at.dy)
          ..lineTo(at.dx + font * .32, low)
          ..lineTo(at.dx + font * .52, top)
          ..lineTo(at.dx + inner.width + font * .66, top),
        _line(font),
      );
      inner.paint(canvas, at + Offset(font * .58, 0));
    },
  );

  Box raised(Box a, Box b, double font) {
    final lift = a.up - font * .1 + b.down * .4;
    return Box(a.width + b.width + 2, math.max(a.up, lift + b.up), a.down, (
      canvas,
      at,
    ) {
      a.paint(canvas, at);
      b.paint(canvas, at + Offset(a.width + 2, -lift));
    });
  }

  Paint _line(double font) => Paint()
    ..style = PaintingStyle.stroke
    ..strokeCap = StrokeCap.round
    ..strokeJoin = StrokeJoin.round
    ..strokeWidth = math.max(1.2, font * .055)
    ..color = Colors.white;

  @override
  bool shouldRepaint(FormulaArt old) =>
      old.term != term || old.result != result || old.tone != tone;
}

class Box {
  const Box(this.width, this.up, this.down, this.paint);
  final double width, up, down;
  final void Function(Canvas canvas, Offset at) paint;
}
