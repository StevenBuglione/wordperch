import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

import 'light.dart';
import 'outdoors.dart';
import 'spec.dart';

extension Indoors on Backdrop {
  Color get _wall => switch (spec.place) {
    Place.study => const Color(0xff5f4437),
    Place.kitchen => const Color(0xffb9a487),
    Place.hall => const Color(0xff7d6a62),
    Place.church => const Color(0xff7c7a82),
    Place.cellar => const Color(0xff55535c),
    Place.workshop => const Color(0xff7b7360),
    Place.theatre => const Color(0xff4a2630),
    Place.train => const Color(0xff6d4a3a),
    Place.cabin => const Color(0xff74523c),
    _ => const Color(0xff8a7068),
  };

  void indoors() {
    final base = spec.color == null
        ? _wall
        : Color.lerp(_wall, spec.color, .45)!;
    final wall = light.dim(Color.lerp(base, light.low, .1)!, -.06);
    final shine = Offset(w * .66, floor - unit * .5);
    canvas.drawRect(
      Offset.zero & size,
      Paint()
        ..shader = ui.Gradient.radial(
          shine,
          math.max(w, h) * .8,
          [shade(wall, .14), wall, shade(wall, -.45)],
          const [0, .4, 1],
        ),
    );
    switch (spec.place) {
      case Place.kitchen:
        _tiles(wall);
        pane(w * .68, unit * .62, unit * .42, unit * .46);
        _shelf(wall, w * .2, unit * .86, unit * .52);
      case Place.study:
        _panels(wall);
        _library(wall);
        pane(w * .74, unit * .5, unit * .32, unit * .74);
      case Place.hall:
        for (final x in [.2, .5, .8]) {
          pane(w * x, unit * .55, unit * .24, unit * .86, arch: true);
        }
        _columns(wall, 4);
      case Place.church:
        pane(
          w * .5,
          unit * .5,
          unit * .42,
          unit * 1.02,
          arch: true,
          glass: true,
        );
        pane(w * .12, unit * .5, unit * .2, unit * .7, arch: true, glass: true);
        pane(w * .88, unit * .5, unit * .2, unit * .7, arch: true, glass: true);
        _columns(wall, 3);
      case Place.cellar:
        _stones(wall);
        pane(w * .68, unit * .86, unit * .24, unit * .2, bars: true);
      case Place.workshop:
        _boards(wall);
        pane(w * .66, unit * .56, unit * .6, unit * .5);
        _shelf(wall, w * .18, unit * .8, unit * .5);
      case Place.theatre:
        _curtains();
      case Place.train:
        _panels(wall);
        pane(w * .3, unit * .5, unit * .5, unit * .42, moving: true);
        pane(
          w * .3 + unit * .6,
          unit * .5,
          unit * .5,
          unit * .42,
          moving: true,
        );
      case Place.cabin:
        _boards(wall);
        for (final x in [.28, .72]) {
          pane(w * x, unit * .62, unit * .28, unit * .28, round: true);
        }
      case _:
        _stripes(wall);
        pane(w * .7, unit * .46, unit * .36, unit * .62);
        _drapes(w * .7, unit * .42, unit * .36, unit * .72);
    }
    _floor(wall);
  }

  void pane(
    double x,
    double up,
    double wide,
    double tall, {
    bool arch = false,
    bool round = false,
    bool bars = false,
    bool glass = false,
    bool moving = false,
  }) {
    final box = Rect.fromLTWH(x - wide / 2, floor - up - tall, wide, tall);
    final hole = round
        ? (Path()..addOval(box))
        : (Path()..addRRect(
            RRect.fromRectAndCorners(
              box,
              topLeft: Radius.circular(arch ? wide / 2 : 3),
              topRight: Radius.circular(arch ? wide / 2 : 3),
              bottomLeft: const Radius.circular(3),
              bottomRight: const Radius.circular(3),
            ),
          ));
    final trim = light.dim(const Color(0xffcdb89a), -.05);
    canvas
      ..drawPath(
        hole,
        Paint()
          ..color = light.low.withValues(alpha: .5)
          ..maskFilter = MaskFilter.blur(BlurStyle.normal, unit * .07),
      )
      ..save()
      ..clipPath(hole)
      ..drawRect(
        box,
        Paint()
          ..shader = ui.Gradient.linear(box.topCenter, box.bottomCenter, [
            light.top,
            light.low,
          ]),
      );
    if (glass) {
      const tones = [0xffb04a4a, 0xffd3a04a, 0xff4a78a8, 0xff4f8a66];
      final cell = wide / 4;
      for (var r = 0; r * cell < tall; r++) {
        for (var c = 0; c < 4; c++) {
          canvas.drawRect(
            Rect.fromLTWH(
              box.left + c * cell + 1,
              box.top + r * cell + 1,
              cell - 2,
              cell - 2,
            ),
            fill(
              Color(tones[(r * 3 + c * 5 + r * c) % 4]).withValues(alpha: .5),
            ),
          );
        }
      }
    } else {
      final orb = Offset(box.right - wide * .3, box.top + tall * .3);
      if (spec.weather == Weather.clear && x > w * .6 && x < w * .78) {
        canvas
          ..drawCircle(
            orb,
            wide * .32,
            Paint()
              ..shader = ui.Gradient.radial(orb, wide * .32, [
                light.glow.withValues(alpha: .6),
                light.glow.withValues(alpha: 0),
              ]),
          )
          ..drawCircle(orb, wide * .08, fill(light.glow));
      }
      final slide = moving ? turn * 24 : 0;
      final land = Path()..moveTo(box.left, box.bottom);
      for (var i = 0.0; i <= wide + 4; i += 4) {
        land.lineTo(
          box.left + i,
          box.bottom - tall * (.2 + .09 * math.sin((i / wide + slide) * 7)),
        );
      }
      land.lineTo(box.right, box.bottom);
      canvas.drawPath(land, fill(light.away(light.dim(light.ground), .25)));
    }
    canvas.restore();
    final line = Paint()
      ..color = trim
      ..style = PaintingStyle.stroke
      ..strokeWidth = math.max(2, unit * .018);
    canvas.drawPath(hole, line);
    if (!round && !glass) {
      canvas.drawLine(box.topCenter, box.bottomCenter, line);
      if (bars) {
        for (final t in [.25, .75]) {
          canvas.drawLine(
            Offset(box.left + wide * t, box.top),
            Offset(box.left + wide * t, box.bottom),
            line,
          );
        }
      } else if (!moving) {
        canvas.drawLine(
          Offset(box.left, box.center.dy),
          Offset(box.right, box.center.dy),
          line,
        );
      }
    }
    if (spec.weather == Weather.rain || spec.weather == Weather.storm) return;
    canvas.drawPath(
      Path()
        ..moveTo(box.left, floor)
        ..lineTo(box.right, floor)
        ..lineTo(box.right - unit * .3, h)
        ..lineTo(box.left - unit * .5, h)
        ..close(),
      Paint()
        ..color = light.glow.withValues(alpha: .09)
        ..blendMode = BlendMode.plus
        ..maskFilter = const MaskFilter.blur(BlurStyle.normal, 6),
    );
  }

  void _floor(Color wall) {
    final c = spec.place == Place.church || spec.place == Place.cellar
        ? shade(wall, -.18)
        : light.dim(const Color(0xff6f4a35));
    canvas
      ..save()
      ..clipRect(Rect.fromLTRB(0, floor, w, h))
      ..drawRect(
        Rect.fromLTRB(0, floor, w, h),
        Paint()
          ..shader = ui.Gradient.linear(Offset(0, floor), Offset(0, h), [
            shade(c, .06),
            shade(c, -.45),
          ]),
      );
    for (var i = -8; i <= 8; i++) {
      canvas.drawLine(
        Offset(w / 2 + i * unit * .16, floor),
        Offset(w / 2 + i * unit * .52, h + unit * .2),
        Paint()
          ..color = const Color(0x24000000)
          ..strokeWidth = 1.4,
      );
    }
    canvas
      ..restore()
      ..drawRect(
        Rect.fromLTRB(0, floor - unit * .05, w, floor),
        fill(shade(wall, -.24)),
      )
      ..drawRect(
        Rect.fromLTRB(0, floor - unit * .055, w, floor - unit * .043),
        fill(shade(wall, .12)),
      );
  }

  void _stripes(Color wall) {
    for (var x = 0.0; x < w; x += unit * .11) {
      canvas.drawRect(
        Rect.fromLTWH(x, 0, unit * .05, floor),
        fill(Colors.white.withValues(alpha: .025)),
      );
    }
  }

  void _panels(Color wall) {
    for (var x = unit * .04; x < w; x += unit * .34) {
      canvas.drawRRect(
        RRect.fromRectAndRadius(
          Rect.fromLTWH(x, floor - unit * .4, unit * .28, unit * .3),
          const Radius.circular(3),
        ),
        fill(shade(wall, -.16)),
      );
    }
  }

  void _boards(Color wall) {
    for (var y = 0.0; y < floor; y += unit * .1) {
      canvas.drawRect(
        Rect.fromLTWH(0, y, w, 1.6),
        fill(const Color(0x30000000)),
      );
    }
  }

  void _tiles(Color wall) {
    final cell = unit * .09;
    for (var y = floor - unit * .54; y < floor; y += cell) {
      for (var x = 0.0; x < w; x += cell) {
        canvas.drawRect(
          Rect.fromLTWH(x + 1, y + 1, cell - 2, cell - 2),
          fill(shade(wall, .16)),
        );
      }
    }
  }

  void _stones(Color wall) {
    final random = math.Random(6);
    final tall = unit * .13;
    for (var r = 0; r * tall < floor; r++) {
      var x = -random.nextDouble() * unit * .2;
      while (x < w) {
        final wide = unit * (.16 + random.nextDouble() * .14);
        canvas.drawRRect(
          RRect.fromRectAndRadius(
            Rect.fromLTWH(x + 1.5, r * tall + 1.5, wide - 3, tall - 3),
            const Radius.circular(4),
          ),
          fill(
            shade(wall, random.nextDouble() * .1 - .05).withValues(alpha: .6),
          ),
        );
        x += wide;
      }
    }
  }

  void _library(Color wall) {
    final random = math.Random(9);
    const tones = [
      0xff8c3d3a,
      0xff3f6a6b,
      0xffb98a42,
      0xff4b5a86,
      0xff6f7a48,
      0xffcab891,
    ];
    final right = w * .74 - unit * .24;
    final step = unit * .25;
    for (var r = 0; r < 6; r++) {
      final y = floor - unit * .5 - r * step;
      if (y < -step) break;
      canvas.drawRect(
        Rect.fromLTRB(0, y - step + 4, right, y),
        fill(shade(wall, -.5)),
      );
      var x = 3.0;
      while (x < right - 8) {
        final wide = unit * (.022 + random.nextDouble() * .024);
        if (random.nextDouble() > .06) {
          final tall = step * (.58 + random.nextDouble() * .26);
          canvas.drawRect(
            Rect.fromLTWH(x, y - tall, wide - 1, tall),
            fill(light.dim(Color(tones[random.nextInt(6)]))),
          );
        }
        x += wide;
      }
      canvas.drawRect(Rect.fromLTRB(0, y, right, y + 5), fill(shade(wall, .1)));
    }
  }

  void _shelf(Color wall, double x, double up, double wide) {
    for (var r = 0; r < 2; r++) {
      final y = floor - up - r * unit * .26;
      canvas.drawRect(
        Rect.fromLTWH(x - wide / 2, y, wide, unit * .02),
        fill(light.dim(const Color(0xff6b4630))),
      );
      const kinds = ['bowl', 'bottle', 'pot', 'cup', 'books'];
      for (var i = 0; i < 4; i++) {
        plant(
          kinds[(i + r * 2) % 5],
          x - wide * .36 + i * wide * .24,
          y,
          .62,
          light.dim(
            const [
              Color(0xffc9a878),
              Color(0xff6f8f7a),
              Color(0xffa8685a),
              Color(0xffd8cfc0),
            ][(i + r) % 4],
          ),
        );
      }
    }
  }

  void _columns(Color wall, int many) {
    for (var i = 0; i < many; i++) {
      final x = w * (i + .5) / many + (many.isEven ? 0 : w / many / 2);
      final wide = unit * .09;
      final box = Rect.fromLTRB(x - wide / 2, 0, x + wide / 2, floor);
      canvas.drawRect(
        box,
        Paint()
          ..shader = ui.Gradient.linear(
            box.centerLeft,
            box.centerRight,
            [shade(wall, -.3), shade(wall, .2), shade(wall, -.4)],
            const [0, .4, 1],
          ),
      );
    }
  }

  void _drapes(double x, double up, double wide, double tall) {
    final c = light.dim(spec.color ?? const Color(0xff8b4148));
    for (final side in [-1, 1]) {
      final edge = x + side * wide * .74;
      final path = Path()
        ..moveTo(edge, floor - up - tall)
        ..lineTo(x + side * wide * .16, floor - up - tall)
        ..quadraticBezierTo(
          x + side * wide * .3,
          floor - up - tall * .4,
          x + side * wide * .52,
          floor - up,
        )
        ..lineTo(edge, floor - up)
        ..close();
      canvas.drawPath(
        path,
        Paint()
          ..shader = ui.Gradient.linear(
            Offset(edge, 0),
            Offset(x + side * wide * .2, 0),
            [shade(c, -.3), shade(c, .1)],
          ),
      );
    }
  }

  void _curtains() {
    final c = spec.color ?? const Color(0xff9a2f38);
    const folds = 9;
    for (final side in [0, 1]) {
      for (var i = 0; i < folds; i++) {
        final wide = w * .05;
        final x = side == 0 ? i * wide * .72 : w - (i + 1) * wide * .72;
        canvas.drawRect(
          Rect.fromLTWH(x, 0, wide * .74, floor),
          Paint()
            ..shader = ui.Gradient.linear(
              Offset(x, 0),
              Offset(x + wide, 0),
              [shade(c, -.45), shade(c, i / folds * .1), shade(c, -.5)],
              const [0, .5, 1],
            ),
        );
      }
    }
    canvas.drawPath(
      Path()
        ..moveTo(w * .46, 0)
        ..lineTo(w * .54, 0)
        ..lineTo(w * .78, floor + unit * .1)
        ..lineTo(w * .22, floor + unit * .1)
        ..close(),
      Paint()
        ..shader = ui.Gradient.linear(Offset.zero, Offset(0, floor), [
          const Color(0x66fff0cc),
          const Color(0x10fff0cc),
        ])
        ..maskFilter = MaskFilter.blur(BlurStyle.normal, unit * .04),
    );
  }
}
