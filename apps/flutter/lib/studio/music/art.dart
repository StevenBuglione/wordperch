import 'dart:math' as math;
import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import 'sample.dart';

enum Art { harbour, lanterns, window, rain, moon, moss, ferry, field }

Future<Uint8List> paintCover(Music music) async {
  const side = 640;
  final recorder = ui.PictureRecorder();
  final canvas = Canvas(recorder)..scale(side / 300);
  _Cover(music.art!).paint(canvas, const Size.square(300));
  _letter(canvas, music);
  final picture = recorder.endRecording();
  final image = await picture.toImage(side, side);
  final bytes = await image.toByteData(format: ui.ImageByteFormat.png);
  image.dispose();
  picture.dispose();
  return bytes!.buffer.asUint8List();
}

void _letter(Canvas canvas, Music music) {
  void words(
    String value,
    double size,
    Color color,
    Alignment at, {
    double edge = 22,
    bool book = false,
    FontWeight weight = FontWeight.w600,
    double tracking = 0,
    TextAlign align = TextAlign.start,
  }) {
    final painter = TextPainter(
      text: TextSpan(
        text: value,
        style: type(
          size,
          book: book,
          color: color,
          weight: weight,
          tracking: tracking,
          height: 1.02,
          optical: true,
        ),
      ),
      textAlign: align,
      textDirection: TextDirection.ltr,
    )..layout(maxWidth: 300 - edge * 2);
    painter.paint(
      canvas,
      at
          .inscribe(
            painter.size,
            Rect.fromLTWH(edge, edge, 300 - edge * 2, 300 - edge * 2),
          )
          .topLeft,
    );
    painter.dispose();
  }

  final title = music.title, artist = music.artist ?? '';
  switch (music.art!) {
    case Art.harbour:
      words(
        title.replaceFirst(' ', '\n'),
        46,
        const Color(0xfffbe6cd),
        Alignment.topLeft,
        book: true,
        weight: FontWeight.w500,
        tracking: -1,
      );
      words(artist, 17, const Color(0xccfbe6cd), Alignment.bottomLeft);
    case Art.lanterns:
      words(
        title,
        31,
        const Color(0xffffe3bd),
        const Alignment(0, .98),
        book: true,
        weight: FontWeight.w500,
      );
    case Art.window:
      words(
        '$title\n$artist',
        20,
        const Color(0xff4a4034),
        Alignment.bottomLeft,
        weight: FontWeight.w500,
      );
    case Art.rain:
      words(
        title.replaceAll(' ', '\n'),
        40,
        const Color(0xffe9f0f5),
        Alignment.topRight,
        weight: FontWeight.w300,
        tracking: -1.4,
        align: TextAlign.end,
      );
    case Art.moon:
      words(
        title.toUpperCase(),
        19,
        const Color(0xffe8e2cf),
        const Alignment(0, .9),
        tracking: 6,
        weight: FontWeight.w500,
      );
    case Art.moss:
      words(
        title,
        30,
        const Color(0xfff0efd8),
        Alignment.topLeft,
        edge: 20,
        book: true,
        weight: FontWeight.w500,
      );
    case Art.ferry:
      words(
        '$title\n$artist',
        21,
        const Color(0xff173447),
        Alignment.topLeft,
        tracking: -.4,
      );
    case Art.field:
      words(
        title.replaceFirst(' ', '\n'),
        64,
        const Color(0xff2b1c0b),
        Alignment.bottomLeft,
        edge: 18,
        weight: FontWeight.w800,
        tracking: -3.4,
      );
  }
}

class _Cover extends CustomPainter {
  const _Cover(this.art);
  final Art art;

  static const _all = Rect.fromLTWH(0, 0, 300, 300);

  @override
  bool shouldRepaint(_Cover old) => old.art != art;

  void _wash(Canvas c, List<Color> colors, [List<double>? stops]) => c.drawRect(
    _all,
    Paint()
      ..shader = LinearGradient(
        begin: Alignment.topCenter,
        end: Alignment.bottomCenter,
        colors: colors,
        stops: stops,
      ).createShader(_all),
  );

  @override
  void paint(Canvas canvas, Size size) => switch (art) {
    Art.harbour => _harbour(canvas),
    Art.lanterns => _lanterns(canvas),
    Art.window => _window(canvas),
    Art.rain => _rain(canvas),
    Art.moon => _moon(canvas),
    Art.moss => _moss(canvas),
    Art.ferry => _ferry(canvas),
    Art.field => _field(canvas),
  };

  void _harbour(Canvas c) {
    _wash(
      c,
      const [Color(0xff15363f), Color(0xff2f6d78), Color(0xffd58a5c)],
      const [0, .42, .66],
    );
    c.drawCircle(
      const Offset(206, 192),
      34,
      Paint()..color = const Color(0xfffbd9a4),
    );
    c.drawRect(
      const Rect.fromLTRB(0, 196, 300, 300),
      Paint()
        ..shader = const LinearGradient(
          begin: Alignment.topCenter,
          end: Alignment.bottomCenter,
          colors: [Color(0xff2c6470), Color(0xff0d2730)],
        ).createShader(const Rect.fromLTRB(0, 196, 300, 300)),
    );
    for (var i = 0; i < 9; i++) {
      final y = 202.0 + i * i * 1.15 + i * 2;
      final half = 32 - i * 2.4 + 7 * math.sin(i * 2.1);
      c.drawRRect(
        RRect.fromRectAndRadius(
          Rect.fromLTRB(206 - half, y, 206 + half, y + 2 + i * .32),
          const Radius.circular(3),
        ),
        Paint()..color = Color.fromRGBO(251, 217, 164, .82 - i * .08),
      );
    }
  }

  void _lanterns(Canvas c) {
    _wash(c, const [Color(0xff2a0d12), Color(0xff6b1f1c), Color(0xff3a1012)]);
    for (final (x, y, r) in const [
      (72.0, 78.0, 34.0),
      (152.0, 138.0, 52.0),
      (236.0, 70.0, 28.0),
      (250.0, 172.0, 20.0),
      (54.0, 186.0, 22.0),
    ]) {
      final at = Offset(x, y);
      c.drawCircle(
        at,
        r * 2.1,
        Paint()
          ..shader = RadialGradient(
            colors: [
              const Color(0xffff9a45).withValues(alpha: .42),
              const Color(0x00ff9a45),
            ],
          ).createShader(Rect.fromCircle(center: at, radius: r * 2.1)),
      );
      final body = Rect.fromCenter(center: at, width: r * 1.7, height: r * 2);
      c.drawOval(
        body,
        Paint()
          ..shader = const RadialGradient(
            center: Alignment(0, .35),
            colors: [Color(0xffffe2a0), Color(0xfff58a3b), Color(0xffc8481f)],
            stops: [0, .55, 1],
          ).createShader(body),
      );
      final rib = Paint()
        ..style = PaintingStyle.stroke
        ..strokeWidth = 1
        ..color = const Color(0x4d6b1f1c);
      for (final part in [.35, .75]) {
        c.drawOval(
          Rect.fromCenter(center: at, width: r * 1.7 * part, height: r * 2),
          rib,
        );
      }
      c.drawLine(
        Offset(x, 0),
        Offset(x, y - r),
        Paint()..color = const Color(0x66ffd9a0),
      );
    }
  }

  void _window(Canvas c) {
    _wash(c, const [Color(0xffe4d9c5), Color(0xffcdbfa5)]);
    final light = Paint()..color = const Color(0xfffff6df);
    for (final (x, y) in const [
      (92.0, 42.0),
      (160.0, 30.0),
      (92.0, 122.0),
      (160.0, 110.0),
    ]) {
      c.drawPath(
        Path()..addPolygon([
          Offset(x, y),
          Offset(x + 58, y - 10),
          Offset(x + 58, y + 58),
          Offset(x, y + 68),
        ], true),
        light,
      );
    }
    c.drawRect(
      const Rect.fromLTRB(0, 216, 300, 217.2),
      Paint()..color = const Color(0x334a4034),
    );
  }

  void _rain(Canvas c) {
    _wash(c, const [Color(0xff2b3b4d), Color(0xff5c7690), Color(0xff8ea5b6)]);
    final random = math.Random(7);
    for (var i = 0; i < 70; i++) {
      final x = random.nextDouble() * 300;
      final y = random.nextDouble() * 300;
      final long = 14 + random.nextDouble() * 70;
      c.drawLine(
        Offset(x, y),
        Offset(x, y + long),
        Paint()
          ..strokeCap = StrokeCap.round
          ..strokeWidth = .8 + random.nextDouble() * 1.8
          ..color = Color.fromRGBO(
            233,
            240,
            245,
            .1 + random.nextDouble() * .3,
          ),
      );
    }
  }

  void _moon(Canvas c) {
    _wash(c, const [Color(0xff0e0f1c), Color(0xff26263f)]);
    const disc = Offset(150, 122);
    c.drawCircle(
      disc,
      96,
      Paint()
        ..shader = const RadialGradient(
          colors: [Color(0x40e8e2cf), Color(0x00e8e2cf)],
        ).createShader(Rect.fromCircle(center: disc, radius: 96)),
    );
    c.drawPath(
      Path.combine(
        PathOperation.difference,
        Path()..addOval(Rect.fromCircle(center: disc, radius: 56)),
        Path()..addOval(
          Rect.fromCircle(center: const Offset(174, 108), radius: 50),
        ),
      ),
      Paint()..color = const Color(0xfff1ead3),
    );
  }

  void _moss(Canvas c) {
    _wash(c, const [Color(0xff2b4229), Color(0xff5d7b4c)]);
    for (var i = 11; i > 0; i--) {
      c.drawOval(
        Rect.fromCenter(
          center: Offset(196 - i * 2.4, 206 + i * 1.6),
          width: i * 34,
          height: i * 25,
        ),
        Paint()
          ..style = PaintingStyle.stroke
          ..strokeWidth = 5
          ..color = Color.lerp(
            const Color(0xffd9dfa8),
            const Color(0xff4a6a40),
            i / 11,
          )!,
      );
    }
  }

  void _ferry(Canvas c) {
    _wash(c, const [Color(0xffdfe9ec), Color(0xffa9c4d1)]);
    for (final (n, color) in const [
      (0, Color(0xff91b0c0)),
      (1, Color(0xff5f879d)),
      (2, Color(0xff2f566d)),
    ]) {
      final base = 156.0 + n * 34;
      final path = Path()..moveTo(0, 300);
      for (var x = 0; x <= 300; x += 6) {
        path.lineTo(
          x.toDouble(),
          base -
              26 * math.sin(x / (46 + n * 13) + n * 1.9).abs() -
              9 * math.sin(x / 17 + n),
        );
      }
      c.drawPath(
        path
          ..lineTo(300, 300)
          ..close(),
        Paint()..color = color,
      );
    }
    c.drawRect(
      const Rect.fromLTRB(0, 252, 300, 300),
      Paint()..color = const Color(0xff173447),
    );
    final boat = Paint()..color = const Color(0xfff6f3ea);
    c
      ..drawPath(
        Path()..addPolygon(const [
          Offset(176, 246),
          Offset(250, 246),
          Offset(240, 260),
          Offset(186, 260),
        ], true),
        boat,
      )
      ..drawRect(const Rect.fromLTRB(194, 234, 232, 246), boat)
      ..drawRect(
        const Rect.fromLTRB(206, 220, 213, 234),
        Paint()..color = const Color(0xffd9573a),
      );
  }

  void _field(Canvas c) {
    _wash(c, const [Color(0xffeab04d), Color(0xffdd9434)]);
    final line = Paint()
      ..style = PaintingStyle.stroke
      ..strokeWidth = 3
      ..color = const Color(0xff2b1c0b);
    for (var i = 0; i < 5; i++) {
      final y = 40.0 + i * 17;
      c.drawPath(
        Path()
          ..moveTo(0, y)
          ..cubicTo(90, y - 26, 190, y + 34, 300, y - 6),
        line,
      );
    }
    for (final (x, y) in const [(84.0, 72.0), (150.0, 58.0), (222.0, 88.0)]) {
      c.save();
      c.translate(x, y);
      c.rotate(-.35);
      c.drawOval(
        Rect.fromCenter(center: Offset.zero, width: 24, height: 17),
        Paint()..color = const Color(0xff2b1c0b),
      );
      c.restore();
    }
  }
}
