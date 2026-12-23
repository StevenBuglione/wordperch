import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import 'light.dart';
import 'spec.dart';

typedef _Body = ({
  Offset head,
  Offset neck,
  Offset hip,
  (Offset, Offset) front,
  (Offset, Offset) back,
  (Offset, Offset) legFront,
  (Offset, Offset) legBack,
});

const _stand = (
  head: Offset(1, -90),
  neck: Offset(0, -79),
  hip: Offset(0, -50),
  front: (Offset(9, -64), Offset(8, -49)),
  back: (Offset(-9, -64), Offset(-8, -49)),
  legFront: (Offset(4, -26), Offset(5, -1)),
  legBack: (Offset(-4, -26), Offset(-5, -1)),
);

_Body _body(Pose pose, double sway) => switch (pose) {
  Pose.walk => (
    head: Offset(3, -90 + sway),
    neck: Offset(1, -79 + sway),
    hip: const Offset(0, -50),
    front: (const Offset(9, -63), Offset(16, -53 + sway)),
    back: (const Offset(-9, -62), const Offset(-14, -52)),
    legFront: (const Offset(8, -27), const Offset(14, -1)),
    legBack: (const Offset(-4, -26), const Offset(-13, -3)),
  ),
  Pose.sit => (
    head: Offset(2, -72 + sway),
    neck: Offset(-1, -61 + sway),
    hip: const Offset(-2, -32),
    front: (const Offset(8, -46), const Offset(17, -37)),
    back: (const Offset(-9, -46), const Offset(4, -37)),
    legFront: (const Offset(19, -32), const Offset(20, -1)),
    legBack: (const Offset(15, -31), const Offset(14, -1)),
  ),
  Pose.kneel => (
    head: Offset(6, -68 + sway),
    neck: Offset(3, -58 + sway),
    hip: const Offset(-2, -28),
    front: (const Offset(12, -44), const Offset(19, -40)),
    back: (const Offset(-6, -44), const Offset(6, -36)),
    legFront: (const Offset(12, -22), const Offset(11, -1)),
    legBack: (const Offset(2, -3), const Offset(-16, -2)),
  ),
  Pose.reach => (
    head: Offset(3, -90 + sway),
    neck: Offset(1, -79 + sway),
    hip: const Offset(0, -50),
    front: (const Offset(14, -72), Offset(27, -76 + sway)),
    back: (const Offset(-9, -64), const Offset(-8, -49)),
    legFront: (const Offset(6, -26), const Offset(8, -1)),
    legBack: (const Offset(-4, -26), const Offset(-7, -1)),
  ),
  Pose.think => (
    head: Offset(3, -89 + sway),
    neck: Offset(0, -79 + sway),
    hip: const Offset(0, -50),
    front: (const Offset(11, -65), Offset(7, -81 + sway)),
    back: (const Offset(-8, -64), const Offset(8, -62)),
    legFront: _stand.legFront,
    legBack: _stand.legBack,
  ),
  Pose.bow => (
    head: Offset(9, -83 + sway),
    neck: Offset(3, -75 + sway),
    hip: const Offset(-2, -49),
    front: (const Offset(10, -60), const Offset(10, -46)),
    back: (const Offset(-5, -60), const Offset(4, -46)),
    legFront: _stand.legFront,
    legBack: _stand.legBack,
  ),
  _ => (
    head: Offset(1, -90 + sway),
    neck: Offset(0, -79 + sway),
    hip: _stand.hip,
    front: _stand.front,
    back: _stand.back,
    legFront: _stand.legFront,
    legBack: _stand.legBack,
  ),
};

const _cloths = [
  Color(0xff3d5a80),
  Color(0xff8a4f5e),
  Color(0xff4f6b57),
  Color(0xff8c6a45),
  Color(0xff5d5480),
];

class FigurePen {
  FigurePen(this.canvas, this.f, this.turn, {bool riding = false})
    : pose = riding ? Pose.sit : f.pose;
  final Pose pose;
  final Canvas canvas;
  final Figure f;
  final double turn;

  late final cloth =
      f.color ?? _cloths[f.id.codeUnits.fold(0, (a, b) => a + b) % 5];
  late final skin = switch (f.skin) {
    'dark' => const Color(0xff6b4433),
    'brown' => const Color(0xff9a6a4a),
    'tan' => const Color(0xffc99570),
    'pale' => const Color(0xffefdccd),
    _ => const Color(0xffdcb094),
  };
  late final locks = f.hairColor ?? const Color(0xff3a2a26);

  Paint fill(Color c) => Paint()..color = c;

  void limb(Offset a, (Offset, Offset) to, double wide, Color color) {
    canvas.drawPath(
      Path()
        ..moveTo(a.dx, a.dy)
        ..quadraticBezierTo(to.$1.dx, to.$1.dy, to.$2.dx, to.$2.dy),
      Paint()
        ..color = color
        ..style = PaintingStyle.stroke
        ..strokeWidth = wide
        ..strokeCap = StrokeCap.round,
    );
  }

  Offset draw() {
    final phase = f.id.length / 7;
    final sway = math.sin((turn * 5 + phase) * math.pi * 2) * .5;
    canvas.save();
    if (f.child) canvas.scale(.66);
    if (pose == Pose.lie) {
      canvas
        ..translate(46, -7)
        ..rotate(-math.pi / 2);
    }
    final b = _body(pose, sway);
    final legs = f.wears == Wears.suit || f.wears == Wears.uniform
        ? cloth
        : shade(cloth, -.45);
    final low = pose == Pose.sit || pose == Pose.kneel;
    final long = f.wears == Wears.dress || f.wears == Wears.robe;
    if (f.hair == Hair.long) {
      canvas.drawPath(
        Path()
          ..moveTo(b.head.dx - 7.4, b.head.dy - 3)
          ..quadraticBezierTo(
            b.head.dx - 12,
            b.head.dy + 14,
            b.head.dx - 8,
            b.head.dy + 24,
          )
          ..lineTo(b.head.dx + 5, b.head.dy + 20)
          ..lineTo(b.head.dx + 6, b.head.dy - 2)
          ..close(),
        fill(locks),
      );
    }
    limb(b.neck + const Offset(-6, 3), b.back, 5.4, shade(cloth, -.24));
    canvas.drawCircle(b.back.$2, 2.8, fill(shade(skin, -.16)));
    if (!long || low) {
      limb(b.hip + const Offset(-3, 0), b.legBack, 7, shade(legs, -.22));
      limb(b.hip + const Offset(3, 0), b.legFront, 7, legs);
      for (final foot in [b.legBack.$2, b.legFront.$2]) {
        canvas.drawOval(
          Rect.fromLTWH(foot.dx - 3.4, foot.dy - 2.6, 11, 4.6),
          fill(const Color(0xff1f1a20)),
        );
      }
    }
    _torso(b, low, long);
    canvas.drawRRect(
      RRect.fromRectAndRadius(
        Rect.fromCenter(
          center: Offset.lerp(b.neck, b.head, .32)!,
          width: 5.4,
          height: 9,
        ),
        const Radius.circular(2),
      ),
      fill(shade(skin, -.14)),
    );
    _head(b.head);
    limb(b.neck + const Offset(5, 4), b.front, 5.6, shade(cloth, .07));
    canvas.drawCircle(b.front.$2, 3, fill(skin));
    canvas.restore();
    return b.front.$2 * (f.child ? .66 : 1);
  }

  void _torso(_Body b, bool low, bool long) {
    final n = b.neck, h = b.hip;
    final hem = long || f.wears == Wears.coat;
    final foot = long ? -2.0 : -24.0;
    final path = Path()
      ..moveTo(n.dx - 4, n.dy)
      ..quadraticBezierTo(n.dx - 11, n.dy + 1, n.dx - 10.5, n.dy + 9)
      ..quadraticBezierTo(h.dx - 7, (n.dy + h.dy) / 2, h.dx - 7.5, h.dy);
    if (hem && low) {
      path
        ..quadraticBezierTo(h.dx - 11, h.dy + 8, h.dx - 7, h.dy + 11)
        ..lineTo(b.legFront.$1.dx - 1, b.legFront.$1.dy + 7)
        ..lineTo(b.legFront.$1.dx + 1, long ? -4 : -18)
        ..lineTo(b.legFront.$1.dx + 8, long ? -4 : -18)
        ..quadraticBezierTo(
          b.legFront.$1.dx + 9,
          b.legFront.$1.dy - 6,
          h.dx + 7,
          h.dy - 4,
        );
    } else if (hem) {
      final flare = long ? 15.0 : 10.0;
      path
        ..quadraticBezierTo(h.dx - flare, h.dy + 18, h.dx - flare - 1, foot)
        ..quadraticBezierTo(h.dx, foot + 3, h.dx + flare + 2, foot)
        ..quadraticBezierTo(h.dx + flare - 1, h.dy + 18, h.dx + 7.5, h.dy);
    } else {
      path.lineTo(h.dx + 7.5, h.dy + (low ? 3 : 0));
    }
    path
      ..quadraticBezierTo(h.dx + 7, (n.dy + h.dy) / 2, n.dx + 10.5, n.dy + 9)
      ..quadraticBezierTo(n.dx + 11, n.dy + 1, n.dx + 4, n.dy)
      ..close();
    canvas
      ..drawPath(path, fill(cloth))
      ..save()
      ..clipPath(path);
    switch (f.wears) {
      case Wears.suit:
        canvas
          ..drawPath(
            Path()
              ..moveTo(n.dx - 1, n.dy)
              ..lineTo(n.dx + 7, n.dy)
              ..lineTo(n.dx + 4, n.dy + 15)
              ..close(),
            fill(const Color(0xffe9e2d6)),
          )
          ..drawRect(
            Rect.fromLTWH(n.dx + 3, n.dy + 1, 2, 12),
            fill(const Color(0xff7a2c34)),
          );
      case Wears.apron:
        canvas.drawPath(
          Path()
            ..moveTo(n.dx, n.dy + 9)
            ..lineTo(n.dx + 12, n.dy + 9)
            ..lineTo(h.dx + 18, h.dy + 34)
            ..lineTo(h.dx - 3, h.dy + 34)
            ..close(),
          fill(const Color(0xffe9e2d6)),
        );
      case Wears.uniform:
        canvas.drawRect(
          Rect.fromLTWH(h.dx - 14, h.dy - 5, 28, 3),
          fill(const Color(0xffd0a04a)),
        );
        for (var i = 0; i < 3; i++) {
          canvas.drawCircle(
            Offset(n.dx + 4, n.dy + 7 + i * 6),
            1.1,
            fill(const Color(0xffd0a04a)),
          );
        }
      case Wears.robe:
        canvas.drawPath(
          Path()
            ..moveTo(n.dx + 1, n.dy)
            ..lineTo(n.dx + 6, n.dy)
            ..lineTo(h.dx + 8, 0)
            ..lineTo(h.dx + 3, 0)
            ..close(),
          fill(shade(cloth, .28)),
        );
      case Wears.dress:
        canvas.drawRect(
          Rect.fromLTWH(h.dx - 14, h.dy - 5, 30, 2.6),
          fill(shade(cloth, .36)),
        );
      case Wears.coat:
        canvas.drawRect(
          Rect.fromLTWH(h.dx + 3, n.dy, 1.4, 60),
          fill(shade(cloth, -.4)),
        );
      case Wears.simple:
        break;
    }
    canvas.restore();
  }

  void _head(Offset at) {
    final hair = fill(locks);
    canvas
      ..drawOval(
        Rect.fromCenter(center: at, width: 13.4, height: 15.6),
        fill(skin),
      )
      ..drawPath(
        Path()
          ..moveTo(at.dx + 6, at.dy - 1)
          ..lineTo(at.dx + 8.4, at.dy + 1.8)
          ..lineTo(at.dx + 6, at.dy + 2.6)
          ..close(),
        fill(skin),
      )
      ..drawOval(
        Rect.fromCenter(
          center: at + const Offset(3.6, -.6),
          width: 1.2,
          height: 1.9,
        ),
        fill(const Color(0xff241c20)),
      );
    if (f.hair == Hair.bald) return;
    canvas.drawPath(
      Path()
        ..moveTo(at.dx + 6.4, at.dy - 3.4)
        ..quadraticBezierTo(at.dx + 5, at.dy - 10, at.dx - 1, at.dy - 9.4)
        ..quadraticBezierTo(at.dx - 9, at.dy - 8.6, at.dx - 8, at.dy + 1)
        ..quadraticBezierTo(at.dx - 7, at.dy + 5, at.dx - 3.6, at.dy + 5)
        ..quadraticBezierTo(at.dx - 4, at.dy - 3, at.dx + 1, at.dy - 4.6)
        ..quadraticBezierTo(at.dx + 4, at.dy - 5, at.dx + 6.4, at.dy - 3.4)
        ..close(),
      hair,
    );
    final top = fill(shade(cloth, -.4));
    switch (f.hair) {
      case Hair.bun:
        canvas.drawCircle(at + const Offset(-7.4, -6), 4.2, hair);
      case Hair.beard:
        canvas.drawPath(
          Path()
            ..moveTo(at.dx + 6.6, at.dy + 2.8)
            ..quadraticBezierTo(at.dx + 7.6, at.dy + 12, at.dx + 1, at.dy + 12)
            ..quadraticBezierTo(at.dx - 5, at.dy + 10, at.dx - 4, at.dy + 2)
            ..quadraticBezierTo(at.dx + 1, at.dy + 5, at.dx + 6.6, at.dy + 2.8)
            ..close(),
          hair,
        );
      case Hair.hat:
        canvas
          ..drawOval(
            Rect.fromCenter(
              center: at + const Offset(0, -6),
              width: 23,
              height: 4,
            ),
            top,
          )
          ..drawRRect(
            RRect.fromRectAndRadius(
              Rect.fromLTWH(at.dx - 7, at.dy - 17, 14, 11.5),
              const Radius.circular(2),
            ),
            top,
          );
      case Hair.cap:
        canvas.drawPath(
          Path()
            ..moveTo(at.dx - 8, at.dy - 3)
            ..quadraticBezierTo(at.dx - 7, at.dy - 13, at.dx + 2, at.dy - 11)
            ..quadraticBezierTo(at.dx + 7, at.dy - 9, at.dx + 7, at.dy - 5)
            ..lineTo(at.dx + 13, at.dy - 3.4)
            ..close(),
          top,
        );
      case Hair.hood:
        canvas.drawPath(
          Path()
            ..moveTo(at.dx + 5, at.dy - 8)
            ..quadraticBezierTo(at.dx - 3, at.dy - 16, at.dx - 10, at.dy - 5)
            ..quadraticBezierTo(at.dx - 13, at.dy + 8, at.dx - 10, at.dy + 14)
            ..lineTo(at.dx + 4, at.dy + 13)
            ..quadraticBezierTo(at.dx - 4, at.dy + 2, at.dx + 5, at.dy - 8)
            ..close(),
          fill(cloth),
        );
      case _:
        break;
    }
  }
}
