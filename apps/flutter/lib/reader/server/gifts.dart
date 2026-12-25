import 'dart:math' as math;

import 'package:flutter/widgets.dart';

import '../perch/pace.dart';
import 'ledge.dart';

enum Gift { ask, voice, music, books, details, parcel }

class GiftsKept extends LedgeArt {
  const GiftsKept(super.dark, this.gifts);
  final List<Gift> gifts;

  static const most = 6;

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
          const [4, 5, 0, 1, 2, 3][i % 6],
          dark: dark,
        ).withValues(alpha: up);
      switch (gift) {
        case Gift.books:
          _books(canvas, paint);
        case Gift.details:
          _cards(canvas, paint, up);
        case Gift.parcel:
          _parcel(canvas, paint, up);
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

  void _books(Canvas canvas, Paint paint) {
    for (final (left, wide, tall) in const [
      (-13.0, 7.0, 27.0),
      (-5.0, 9.0, 31.0),
      (5.0, 7.0, 24.0),
    ]) {
      canvas.drawPath(
        Path()
          ..fillType = PathFillType.evenOdd
          ..addRRect(RRect.fromLTRBR(left, -tall, left + wide, 0, _edge))
          ..addRect(
            Rect.fromLTRB(left + 1.8, 5 - tall, left + wide - 1.8, 7 - tall),
          )
          ..addRect(Rect.fromLTRB(left + 1.8, -6, left + wide - 1.8, -4.4)),
        paint,
      );
    }
  }

  void _cards(Canvas canvas, Paint paint, double up) {
    final paper = Paint()
      ..color = (dark ? const Color(0xfff3e9d6) : const Color(0xffe9d9b8))
          .withValues(alpha: up);
    canvas
      ..drawRRect(RRect.fromLTRBR(-10, -27, 6, -10, _edge), paper)
      ..drawRRect(
        RRect.fromLTRBR(-6, -23, 10, -8, _edge),
        Paint()
          ..color = Color.lerp(
            paper.color,
            const Color(0xff8c7a5c),
            .22,
          )!.withValues(alpha: up),
      )
      ..drawPath(
        Path()
          ..fillType = PathFillType.evenOdd
          ..addRRect(RRect.fromLTRBR(-13, -16, 13, 0, _edge))
          ..addRRect(
            RRect.fromLTRBR(-4, -11, 4, -5.4, const Radius.circular(1.4)),
          ),
        paint,
      );
  }

  void _parcel(Canvas canvas, Paint paint, double up) {
    final string = Paint()
      ..style = PaintingStyle.stroke
      ..strokeWidth = 1.8
      ..color = (dark ? const Color(0xfff3e9d6) : const Color(0xfffff6e4))
          .withValues(alpha: up);
    final bow = Paint()
      ..style = PaintingStyle.stroke
      ..strokeWidth = 1.8
      ..color = paint.color;
    canvas
      ..drawRRect(RRect.fromLTRBR(-12.5, -21, 12.5, 0, _edge), paint)
      ..drawLine(const Offset(0, -21), Offset.zero, string)
      ..drawLine(const Offset(-12.5, -11), const Offset(12.5, -11), string)
      ..drawOval(const Rect.fromLTRB(-8, -27, 0, -21.4), bow)
      ..drawOval(const Rect.fromLTRB(0, -27, 8, -21.4), bow);
  }

  static const _edge = Radius.circular(1.8);
}
