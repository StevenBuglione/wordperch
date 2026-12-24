import 'dart:math' as math;

import 'package:flutter/widgets.dart';

import '../../reader/perch/pace.dart';
import '../../reader/perch/shapes.dart';
import '../../ui/book_cloth.dart';
import 'bird.dart';
import 'facts.dart';

const _feathers = [
  Color(0xffc4573a),
  Color(0xff3b7fb8),
  Color(0xff5f8f45),
  Color(0xffb0527c),
  Color(0xff6a5bb0),
  Color(0xff1f8c8c),
  Color(0xff94694a),
];

Color feather(int index, {required bool dark}) {
  final color = _feathers[index % _feathers.length];
  return dark ? Color.lerp(color, const Color(0xffffffff), .24)! : color;
}

abstract class LedgeArt {
  const LedgeArt(this.dark);
  final bool dark;
  double get width;
  void paint(Canvas canvas, double t);

  Color get ink => dark ? const Color(0xffffffff) : const Color(0xff1c1c1e);
}

class PeopleOnLine extends LedgeArt {
  const PeopleOnLine(
    super.dark,
    this.people,
    this.invited, {
    this.asleep = false,
  });
  final int people, invited;
  final bool asleep;

  static const most = 5, step = 31.0;
  int get birds => math.min(people, most);
  int get eggs => math.min(invited, people > 3 ? 1 : 2);

  @override
  double get width => birds * step + 10 + eggs * 20;

  @override
  void paint(Canvas canvas, double t) {
    for (var i = 0; i < birds; i++) {
      final from = .5 + i * .16, there = seg(t, from, from + .55);
      if (there <= 0) continue;
      final settle = math.sin(seg(t, from + .5, from + .8) * math.pi);
      _bird(
        canvas,
        Offset(
          18 + i * step + (1 - out(there)) * 60,
          -math.sin(out(there) * math.pi) * 14 - (1 - out(there)) * 46,
        ),
        i,
        there,
        1 - .1 * settle,
      );
    }
    for (var i = 0; i < eggs; i++) {
      _egg(
        canvas,
        Offset(birds * step + 14 + i * 20, 0),
        smooth(seg(t, .9, 1.4)),
      );
    }
  }

  void _bird(Canvas canvas, Offset at, int index, double shown, double tall) {
    const flips = [false, false, false, true, false, false];
    const sizes = [1.0, .93, 1.02, .82, .95, .9];
    final size = .066 * sizes[index % sizes.length];
    canvas
      ..save()
      ..translate(at.dx, at.dy)
      ..scale(flips[index % flips.length] ? -size : size, size * tall)
      ..translate(-516, -749)
      ..drawPath(
        birdShape,
        Paint()
          ..color = feather(
            index,
            dark: dark,
          ).withValues(alpha: within(shown * 3)),
      );
    if (asleep) {
      canvas.drawCircle(
        const Offset(661, 320),
        22,
        Paint()..color = feather(index, dark: dark),
      );
    }
    canvas.restore();
  }

  void _egg(Canvas canvas, Offset at, double shown) {
    if (shown <= 0) return;
    final shell = Path()
      ..moveTo(0, 0)
      ..cubicTo(-10.5, 0, -10, -12, -6.4, -17.6)
      ..cubicTo(-3.4, -22.4, 3.4, -22.4, 6.4, -17.6)
      ..cubicTo(10, -12, 10.5, 0, 0, 0);
    canvas
      ..save()
      ..translate(at.dx, at.dy)
      ..rotate(.1)
      ..drawPath(
        shell,
        Paint()
          ..shader = const LinearGradient(
            begin: Alignment.topLeft,
            end: Alignment.bottomRight,
            colors: [Color(0xffd9ecea), Color(0xff93bfc0)],
          ).createShader(const Rect.fromLTWH(-9, -21, 18, 21)),
      );
    for (final (x, y, r) in const [
      (-3.0, -12.0, 1.1),
      (2.6, -15.4, .8),
      (3.6, -8.2, 1.2),
      (-1.0, -5.2, .8),
      (-4.8, -7.4, .7),
    ]) {
      canvas.drawCircle(
        Offset(x, y),
        r,
        Paint()..color = const Color(0xff5b7f86).withValues(alpha: .75),
      );
    }
    canvas.restore();
  }
}

class BooksOnShelf extends LedgeArt {
  const BooksOnShelf(super.dark, this.libraries);
  final Map<String, int> libraries;

  static const most = 13;

  List<int> get _shelves {
    final books = libraries.values.fold(0, (a, b) => a + b);
    if (books <= most) return [...libraries.values];
    return [
      for (final count in libraries.values)
        math.max(1, (count / books * most).round()),
    ];
  }

  @override
  double get width =>
      _shelves.fold(0.0, (sum, books) => sum + books * 10.6 + 9);

  @override
  void paint(Canvas canvas, double t) {
    final random = SteadyRandom(77);
    var x = 0.0, index = 0;
    for (final books in _shelves) {
      for (var i = 0; i < books; i++) {
        final wide = 6.6 + random.next() * 4.6, tall = 25 + random.next() * 13;
        final leans = i == books - 1 && books > 3;
        final up = out(seg(t, .2 + index * .04, .6 + index * .04));
        if (up > 0) _spine(canvas, x, wide, tall, index, up, leans: leans);
        x += wide + 1 + (leans ? 7 : 0);
        index++;
      }
      x += 7;
    }
  }

  void _spine(
    Canvas canvas,
    double x,
    double wide,
    double tall,
    int index,
    double up, {
    required bool leans,
  }) {
    final cloth = BookCloth.of('spine ${index * 7}');
    final color = dark
        ? Color.lerp(cloth.ground, const Color(0xffffffff), .2)!
        : cloth.ground;
    final shape = RRect.fromRectAndCorners(
      Rect.fromLTWH(0, -tall, wide, tall),
      topLeft: const Radius.circular(1.6),
      topRight: const Radius.circular(1.6),
    );
    canvas
      ..save()
      ..translate(x + (leans ? 7.5 : 0), (1 - up) * 10);
    if (leans) canvas.rotate(-.2);
    canvas.drawRRect(
      shape,
      Paint()..color = color.withValues(alpha: within(up)),
    );
    final foil = Paint()
      ..color = cloth.foil.withValues(alpha: .8 * within(up))
      ..strokeWidth = 1;
    for (final y in index.isEven ? const [5.0, 7.5] : const [6.0]) {
      canvas.drawLine(
        Offset(1.4, y - tall),
        Offset(wide - 1.4, y - tall),
        foil,
      );
    }
    canvas
      ..drawLine(const Offset(1.4, -5), Offset(wide - 1.4, -5), foil)
      ..restore();
  }
}

class NightsKept extends LedgeArt {
  const NightsKept(super.dark, this.nights);
  final List<Night> nights;

  static const step = 18.5;

  @override
  double get width => (nights.length + 1) * step - 4;

  @override
  void paint(Canvas canvas, double t) {
    for (final (i, night) in nights.indexed) {
      final up = out(seg(t, .3 + i * .06, .7 + i * .06));
      if (night == Night.before) continue;
      if (night == Night.kept) {
        _page(canvas, i * step, up);
      } else {
        _gap(canvas, i * step, up, missed: night == Night.missed);
      }
    }
    _gap(canvas, nights.length * step, out(seg(t, .8, 1.2)), missed: false);
  }

  static const _tall = 20.0, _wide = 14.5, _ear = 4.6;

  void _page(Canvas canvas, double x, double up) {
    final paper = Path()
      ..moveTo(0, 0)
      ..lineTo(0, -_tall)
      ..lineTo(_wide - _ear, -_tall)
      ..lineTo(_wide, -_tall + _ear)
      ..lineTo(_wide, 0)
      ..close();
    final line = Paint()
      ..strokeWidth = 1.1
      ..color = const Color(0xff8c7a5c).withValues(alpha: .55 * up);
    canvas
      ..save()
      ..translate(x, (1 - up) * 8)
      ..drawPath(
        paper,
        Paint()
          ..color = (dark ? const Color(0xfff3e9d6) : const Color(0xffe9d9b8))
              .withValues(alpha: up),
      )
      ..drawPath(
        Path()
          ..moveTo(_wide - _ear, -_tall)
          ..lineTo(_wide - _ear, -_tall + _ear)
          ..lineTo(_wide, -_tall + _ear)
          ..close(),
        Paint()..color = const Color(0xffc3ab80).withValues(alpha: up),
      );
    for (final y in const [-12.4, -9.0, -5.6]) {
      canvas.drawLine(Offset(3, y), Offset(_wide - 3, y), line);
    }
    canvas.restore();
  }

  void _gap(Canvas canvas, double x, double shown, {required bool missed}) {
    final color = missed
        ? (dark ? const Color(0xffffbf66) : const Color(0xffa34a00))
        : ink.withValues(alpha: .34);
    final paint = Paint()
      ..style = PaintingStyle.stroke
      ..strokeWidth = missed ? 1.8 : 1.2
      ..color = color.withValues(alpha: color.a * shown);
    final outline = Path()
      ..moveTo(x + .8, 0)
      ..lineTo(x + .8, -_tall + .8)
      ..lineTo(x + _wide - .8, -_tall + .8)
      ..lineTo(x + _wide - .8, 0);
    for (final part in outline.computeMetrics()) {
      for (var at = 0.0; at < part.length; at += 5.2) {
        canvas.drawPath(part.extractPath(at, at + 3), paint);
      }
    }
  }
}

class GiftsKept extends LedgeArt {
  const GiftsKept(super.dark, this.gifts);
  final List<Gift> gifts;

  static const step = 40.0;

  @override
  double get width => gifts.length * step;

  @override
  void paint(Canvas canvas, double t) {
    for (final (i, gift) in gifts.indexed) {
      final up = out(seg(t, .4 + i * .1, .9 + i * .1));
      if (up <= 0) continue;
      canvas
        ..save()
        ..translate(i * step + step / 2, (1 - up) * 8);
      final paint = Paint()
        ..color = feather(
          const [4, 5, 0][i % 3],
          dark: dark,
        ).withValues(alpha: up);
      switch (gift) {
        case Gift.ask:
          _lantern(canvas, paint, up);
        case Gift.voice:
          _bell(canvas, paint);
        case Gift.music:
          _horn(canvas, paint);
      }
      canvas.restore();
    }
  }

  void _lantern(Canvas canvas, Paint paint, double up) {
    canvas
      ..drawRRect(
        RRect.fromLTRBR(-8.5, -3.4, 8.5, 0, const Radius.circular(1.4)),
        paint,
      )
      ..drawPath(
        Path()
          ..fillType = PathFillType.evenOdd
          ..addRRect(
            RRect.fromLTRBR(-7.5, -23, 7.5, -4.6, const Radius.circular(4)),
          )
          ..addRRect(
            RRect.fromLTRBR(-5, -20.6, 5, -6.8, const Radius.circular(2.6)),
          ),
        paint,
      )
      ..drawPath(
        Path()
          ..moveTo(-6, -24)
          ..lineTo(-2.6, -28)
          ..lineTo(2.6, -28)
          ..lineTo(6, -24)
          ..close(),
        paint,
      )
      ..drawPath(
        Path()
          ..moveTo(0, -18)
          ..cubicTo(4.6, -13, 3.6, -8.4, 0, -8.4)
          ..cubicTo(-3.6, -8.4, -4.6, -13, 0, -18),
        Paint()..color = const Color(0xffffc65a).withValues(alpha: up),
      )
      ..drawArc(
        const Rect.fromLTRB(-4.4, -34, 4.4, -24.6),
        math.pi,
        math.pi,
        false,
        Paint()
          ..style = PaintingStyle.stroke
          ..strokeWidth = 1.8
          ..color = paint.color,
      );
  }

  void _bell(Canvas canvas, Paint paint) => canvas
    ..drawCircle(const Offset(0, -2.4), 2.6, paint)
    ..drawPath(
      Path()
        ..moveTo(-12, -5)
        ..cubicTo(-7.4, -8.6, -8.6, -14, -7, -18.4)
        ..cubicTo(-5.4, -23, 5.4, -23, 7, -18.4)
        ..cubicTo(8.6, -14, 7.4, -8.6, 12, -5)
        ..close(),
      paint,
    )
    ..drawRRect(
      RRect.fromLTRBR(-1.9, -32, 1.9, -20, const Radius.circular(1.9)),
      paint,
    );

  void _horn(Canvas canvas, Paint paint) => canvas
    ..drawRRect(
      RRect.fromLTRBR(-12, -8.6, 8, 0, const Radius.circular(1.8)),
      paint,
    )
    ..drawPath(
      Path()
        ..moveTo(-6.4, -10)
        ..cubicTo(-10, -17, -4.4, -20, 2.6, -21.4)
        ..cubicTo(3.6, -26, 6.6, -31, 10.6, -33.6)
        ..cubicTo(14.6, -28, 16.4, -19.6, 14.4, -12.6)
        ..cubicTo(9.4, -12.6, 5.4, -14, 3.4, -17)
        ..cubicTo(-2, -16, -4.6, -14.6, -3.2, -10)
        ..close(),
      paint,
    );
}

class LetterWaiting extends LedgeArt {
  const LetterWaiting(super.dark);

  @override
  double get width => 44;

  @override
  void paint(Canvas canvas, double t) => paintEnvelope(
    canvas,
    const Rect.fromLTWH(0, -28.4, 42, 28.2),
    dark: dark,
    shown: smooth(seg(t, .5, 1)),
  );
}

class LedgePainter extends CustomPainter {
  LedgePainter(this.art, this.clock) : super(repaint: clock);
  final LedgeArt art;
  final SceneClock clock;

  @override
  void paint(Canvas canvas, Size size) {
    canvas
      ..save()
      ..translate(0, size.height);
    art.paint(canvas, clock.seconds);
    canvas.restore();
  }

  @override
  bool shouldRepaint(LedgePainter old) => old.art != art;
}

abstract interface class SceneClock implements Listenable {
  double get seconds;
}
