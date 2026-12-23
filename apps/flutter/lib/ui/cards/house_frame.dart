import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import 'mind_kit.dart';
import 'shell.dart';

class HousePlan {
  HousePlan(Size size, int count) {
    final n = count.clamp(1, 6);
    const side = 30.0, gap = 7.0;
    final wide = size.width - side * 2;
    final odd = n.isOdd;
    final floors = n ~/ 2;
    final peak = math.min(odd ? 158.0 : 84.0, size.height * (odd ? .36 : .2));
    final tall = math.min(
      wide * (floors == 1 ? .66 : .5),
      (size.height - peak - 44 - gap * (floors + 1)) / math.max(floors, 1),
    );
    final body = tall * floors + gap * (floors + 1);
    final top = math.max(12.0, (size.height - peak - body - 26) * .45);
    walls = Rect.fromLTWH(side, top + peak, wide, body);
    roof = Path()
      ..moveTo(size.width / 2, top)
      ..lineTo(size.width - 8, top + peak)
      ..lineTo(8, top + peak)
      ..close();
    final half = (wide - gap * 3) / 2;
    for (var f = floors - 1; f >= 0; f--) {
      for (final x in [walls.left + gap, walls.left + gap * 2 + half]) {
        rooms.add(
          Rect.fromLTWH(x, walls.top + gap + f * (tall + gap), half, tall),
        );
      }
    }
    if (odd) {
      rooms.add(
        Rect.fromLTWH(
          size.width / 2 - wide * .2,
          top + peak * .38,
          wide * .4,
          peak * .56,
        ),
      );
    }
  }
  late final Rect walls;
  late final Path roof;
  final rooms = <Rect>[];
}

class HouseFrame extends CustomPainter {
  HouseFrame(this.plan, this.tint);
  final HousePlan plan;
  final BookTint tint;
  @override
  void paint(Canvas canvas, Size size) {
    final wall = plan.walls;
    canvas
      ..drawRect(wall.inflate(16), glowPaint(tint.glow, 46, .3))
      ..drawOval(
        Rect.fromCenter(
          center: wall.bottomCenter + const Offset(0, 5),
          width: size.width * .96,
          height: 26,
        ),
        glowPaint(Colors.black, 12, .8),
      )
      ..drawPath(
        plan.roof,
        Paint()
          ..shader = const LinearGradient(
            begin: Alignment.topCenter,
            end: Alignment.bottomCenter,
            colors: [Color(0xff6b4650), Color(0xff33222b)],
          ).createShader(plan.roof.getBounds()),
      )
      ..drawRect(
        wall,
        Paint()
          ..shader = const LinearGradient(
            begin: Alignment.topCenter,
            end: Alignment.bottomCenter,
            colors: [Color(0xffdccfb9), Color(0xffa89a83)],
          ).createShader(wall),
      );
  }

  @override
  bool shouldRepaint(HouseFrame old) => old.plan != plan || old.tint != tint;
}

class DustSheet extends CustomPainter {
  @override
  void paint(Canvas canvas, Size size) {
    final w = size.width, h = size.height;
    final low = h * .97;
    final cloth = Path()
      ..moveTo(w * .02, low)
      ..cubicTo(w * .03, h * .3, w * .14, h * .07, w * .5, h * .06)
      ..cubicTo(w * .86, h * .07, w * .97, h * .3, w * .98, low);
    const n = 9;
    for (var i = 0; i < n; i++) {
      final x = w * (.98 - .96 * i / n), to = w * (.98 - .96 * (i + 1) / n);
      cloth.quadraticBezierTo((x + to) / 2, low - h * .055, to, low);
    }
    cloth.close();
    canvas
      ..drawPath(cloth, glowPaint(Colors.black, 9, .5))
      ..drawPath(
        cloth,
        Paint()
          ..shader = const LinearGradient(
            begin: Alignment.topLeft,
            end: Alignment.bottomRight,
            colors: [Color(0xfff3eee4), Color(0xff9c968e)],
          ).createShader(Offset.zero & size),
      );
    for (var k = -4; k <= 4; k++) {
      canvas.drawPath(
        Path()
          ..moveTo(w * (.5 + k * .065), h * (.13 + k.abs() * .025))
          ..quadraticBezierTo(
            w * (.5 + k * .1),
            h * .5,
            w * (.5 + k * .112),
            low - h * .05,
          ),
        Paint()
          ..style = PaintingStyle.stroke
          ..strokeWidth = math.max(1, w * .006)
          ..color = const Color(0x38473f37),
      );
    }
  }

  @override
  bool shouldRepaint(DustSheet old) => false;
}
