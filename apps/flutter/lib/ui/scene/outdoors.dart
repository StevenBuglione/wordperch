import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

import 'light.dart';
import 'shape.dart';
import 'spec.dart';
import 'things.dart';

class Backdrop {
  Backdrop(this.canvas, this.size, this.spec, this.light, this.turn);
  final Canvas canvas;
  final Size size;
  final SceneSpec spec;
  final SceneLight light;
  final double turn;

  double get w => size.width;
  double get h => size.height;
  double get floor => h * .72;
  double get unit => math.min(h * .5, w * .74);
  double swing(double speed, [double at = 0]) =>
      math.sin((turn * speed + at) * math.pi * 2);
  Paint fill(Color c) => Paint()..color = c;

  void sky([double to = 1]) {
    final area = Rect.fromLTWH(0, 0, w, h * to);
    canvas.drawRect(
      Offset.zero & size,
      Paint()
        ..shader = ui.Gradient.linear(
          Offset.zero,
          Offset(0, floor),
          [light.top, Color.lerp(light.top, light.low, .55)!, light.low],
          const [0, .55, 1],
        ),
    );
    final heavy = spec.weather.index >= Weather.cloud.index;
    final night = spec.hour == Hour.night;
    if ((night || spec.place == Place.space) && !heavy) _stars(area);
    final orb = Offset(w * .72, night ? h * .2 : floor * _height);
    if (!spec.bare && (!heavy || spec.weather == Weather.wind)) {
      canvas
        ..drawCircle(
          orb,
          unit * .5,
          Paint()
            ..shader = ui.Gradient.radial(orb, unit * .5, [
              light.glow.withValues(alpha: .55),
              light.glow.withValues(alpha: 0),
            ]),
        )
        ..drawCircle(orb, unit * .085, fill(light.glow));
    }
    if (spec.weather != Weather.clear || !night) _clouds();
  }

  double get _height => switch (spec.hour) {
    Hour.day => .24,
    Hour.dawn => .68,
    _ => .74,
  };

  void _stars(Rect area) {
    final random = math.Random(11);
    for (var i = 0; i < 90; i++) {
      final at = Offset(
        random.nextDouble() * w,
        math.pow(random.nextDouble(), 1.4) * floor,
      );
      final shine = .3 + .5 * (.5 + .5 * swing(6, random.nextDouble()));
      canvas.drawCircle(
        at,
        .5 + random.nextDouble(),
        fill(Colors.white.withValues(alpha: shine)),
      );
    }
  }

  void _clouds() {
    final random = math.Random(5);
    final many = spec.weather == Weather.clear ? 3 : 7;
    for (var i = 0; i < many; i++) {
      final wide = unit * (.35 + random.nextDouble() * .5);
      final x =
          ((random.nextDouble() + turn * (i.isEven ? 1 : 2)) % 1) *
              (w + wide * 2) -
          wide;
      final y = h * (.06 + random.nextDouble() * .3);
      final c = Color.lerp(
        light.low,
        spec.hour == Hour.night ? light.top : Colors.white,
        .4,
      )!.withValues(alpha: spec.weather == Weather.clear ? .28 : .42);
      for (var k = 0; k < 4; k++) {
        canvas.drawOval(
          Rect.fromCenter(
            center: Offset(x + (k - 1.5) * wide * .3, y - (k % 2) * wide * .06),
            width: wide * (.5 + (k % 3) * .14),
            height: wide * .16,
          ),
          Paint()
            ..color = c
            ..maskFilter = MaskFilter.blur(BlurStyle.normal, wide * .05),
        );
      }
    }
  }

  void range(
    double base,
    double tall,
    double far,
    int seed, {
    bool sharp = false,
    Color? color,
  }) {
    final random = math.Random(seed);
    final a = random.nextDouble() * 9, b = random.nextDouble() * 9;
    final path = Path()..moveTo(0, h);
    for (var x = 0.0; x <= w + 6; x += 6) {
      final t = x / unit;
      final wave = sharp
          ? (1 - ((t * 1.1 + a) % 2 - 1).abs()) * .7 +
                (1 - ((t * 2.7 + b) % 2 - 1).abs()) * .3
          : .5 + .32 * math.sin(t * 2.1 + a) + .18 * math.sin(t * 4.3 + b);
      path.lineTo(x, base - tall * wave);
    }
    path
      ..lineTo(w, h)
      ..close();
    final c = light.away(light.dim(color ?? light.ground), far);
    canvas.drawPath(
      path,
      Paint()
        ..shader = ui.Gradient.linear(
          Offset(0, base - tall),
          Offset(0, base + tall * .6),
          [shade(c, .10), c],
        ),
    );
  }

  void plant(String kind, double x, double y, double scale, Color color) {
    final look = looks[kind];
    if (look == null) return;
    final tall = unit * .78 * look.tall * scale;
    canvas
      ..save()
      ..translate(x, y)
      ..scale(tall / 100);
    for (final (tone, d) in look.parts) {
      final c = switch (tone) {
        'n' || 'm' => shade(color, -.45),
        'b' => shade(color, -.2),
        'c' => shade(color, .12),
        'l' => light.lamps ? const Color(0xffffd98a) : shade(color, -.3),
        _ => color,
      };
      canvas.drawPath(shape(d), fill(c));
    }
    canvas.restore();
  }

  void row(
    String kind,
    double y,
    double scale,
    double far,
    int many,
    int seed,
    Color color,
  ) {
    final random = math.Random(seed);
    for (var i = 0; i < many; i++) {
      plant(
        kind,
        w * ((i + random.nextDouble() * .7) / many),
        y + unit * .03 * random.nextDouble(),
        scale * (.8 + random.nextDouble() * .4),
        light.away(light.dim(color), far),
      );
    }
  }

  void ground(Color color, [double? from]) {
    final top = from ?? floor - unit * .06;
    final c = light.dim(color);
    canvas.drawRect(
      Rect.fromLTRB(0, top, w, h),
      Paint()
        ..shader = ui.Gradient.linear(
          Offset(0, top),
          Offset(0, h),
          [Color.lerp(c, light.low, .22)!, c, shade(c, -.35)],
          const [0, .3, 1],
        ),
    );
  }

  void water(double top, [double? bottom]) {
    final end = bottom ?? h;
    final c = Color.lerp(light.dim(const Color(0xff2f6484)), light.low, .22)!;
    canvas
      ..save()
      ..clipRect(Rect.fromLTRB(0, top, w, end))
      ..drawRect(
        Rect.fromLTRB(0, top, w, end),
        Paint()
          ..shader = ui.Gradient.linear(Offset(0, top), Offset(0, end), [
            Color.lerp(c, light.low, .4)!,
            shade(c, -.4),
          ]),
      );
    final rough = spec.weather == Weather.storm ? 3.0 : 1.0;
    for (var k = 0; k < 9; k++) {
      final y = top + (end - top) * math.pow((k + .5) / 9, 1.5);
      final path = Path()..moveTo(0, y);
      for (var x = 0.0; x <= w + 8; x += 8) {
        path.lineTo(
          x,
          y +
              math.sin(x / (26 + k * 9) + turn * math.pi * 8 + k) *
                  (1 + k * .5) *
                  rough,
        );
      }
      canvas.drawPath(
        path,
        Paint()
          ..color = light.glow.withValues(alpha: .10 + k * .012)
          ..style = PaintingStyle.stroke
          ..strokeWidth = 1 + k * .25,
      );
    }
    for (var i = 0; i < 12; i++) {
      final y = top + (end - top) * (i + 1) / 13;
      final wide = unit * (.05 + .1 * (.5 + .5 * swing(9, i * .37)));
      canvas.drawLine(
        Offset(w * .72 - wide, y),
        Offset(w * .72 + wide, y),
        Paint()
          ..color = light.glow.withValues(alpha: .30 * (1 - i / 14))
          ..strokeWidth = 1.6
          ..strokeCap = StrokeCap.round,
      );
    }
    canvas.restore();
  }

  void path(Color color) => canvas.drawPath(
    Path()
      ..moveTo(w * .54, floor - unit * .05)
      ..quadraticBezierTo(w * .34, floor + unit * .1, w * .2, h)
      ..lineTo(w * .86, h)
      ..quadraticBezierTo(
        w * .66,
        floor + unit * .08,
        w * .58,
        floor - unit * .05,
      )
      ..close(),
    fill(light.dim(color).withValues(alpha: .7)),
  );

  void skyline(double base, double tall, double far, int seed) {
    final random = math.Random(seed);
    final c = light.away(light.dim(const Color(0xff555b73)), far);
    var x = -unit * .05;
    while (x < w) {
      final wide = unit * (.09 + random.nextDouble() * .15);
      final high = tall * (.4 + random.nextDouble() * .6);
      final box = Rect.fromLTWH(x, base - high, wide, high + unit * .2);
      canvas.drawRect(box, fill(c));
      if (random.nextDouble() > .6) {
        canvas.drawPath(
          Path()
            ..moveTo(box.left, box.top)
            ..lineTo(box.center.dx, box.top - wide * .7)
            ..lineTo(box.right, box.top)
            ..close(),
          fill(c),
        );
      }
      final gap = unit * .036;
      for (var a = box.left + gap * .7; a < box.right - gap * .6; a += gap) {
        for (var b = box.top + gap; b < base - gap; b += gap * 1.3) {
          if (random.nextDouble() > .42) continue;
          canvas.drawRect(
            Rect.fromLTWH(a, b, gap * .42, gap * .6),
            fill(
              (light.lamps ? const Color(0xffffd08a) : light.low).withValues(
                alpha: light.lamps ? .8 * (1 - far) : .3,
              ),
            ),
          );
        }
      }
      x += wide + unit * .008;
    }
  }

  void outdoors() {
    const green = Color(0xff5d8656), leaf = Color(0xff47704f);
    const stone = Color(0xff74727e), sand = Color(0xffd3b483);
    final snow = spec.weather == Weather.snow;
    final grass = snow ? const Color(0xffdfe7f0) : green;
    if (spec.place == Place.cave) return _cave();
    sky();
    switch (spec.place) {
      case Place.space:
        final at = Offset(w * .3, h * 1.12);
        canvas
          ..drawCircle(
            at,
            h * .62,
            Paint()
              ..shader = ui.Gradient.radial(
                at,
                h * .62,
                spec.bare
                    ? const [
                        Color(0xff8b8c93),
                        Color(0xffa9aab0),
                        Color(0x00a9aab0),
                      ]
                    : const [
                        Color(0xff31507e),
                        Color(0xff4d7fb0),
                        Color(0x005f9fd8),
                      ],
                const [0, .82, 1],
              ),
          )
          ..drawCircle(
            at,
            h * .53,
            fill(spec.bare ? const Color(0xff85868d) : const Color(0xff2c4a74)),
          );
      case Place.mountain:
        range(floor - unit * .1, unit * .9, .62, 3, sharp: true, color: stone);
        range(floor, unit * .62, .34, 8, sharp: true, color: stone);
        row('pine', floor + unit * .02, .26, .22, 13, 4, leaf);
        ground(snow ? grass : const Color(0xff66705f));
      case Place.forest:
        range(floor, unit * .34, .6, 2, color: leaf);
        row('pine', floor - unit * .02, .5, .55, 13, 3, leaf);
        row('tree', floor, .62, .3, 7, 9, leaf);
        ground(snow ? grass : const Color(0xff4d6146));
        row('pine', floor + unit * .06, .95, .06, 3, 21, leaf);
      case Place.desert:
        range(floor - unit * .06, unit * .3, .5, 4, color: sand);
        range(floor + unit * .02, unit * .2, .22, 9, color: sand);
        ground(sand, floor);
      case Place.sea:
        water(h * .56);
      case Place.shore:
        range(h * .57, unit * .2, .55, 6, color: grass);
        water(h * .54, floor + unit * .05);
        ground(sand, floor + unit * .01);
      case Place.river:
        range(floor - unit * .16, unit * .34, .55, 5, color: grass);
        row('tree', floor - unit * .14, .26, .42, 9, 2, leaf);
        ground(grass, floor - unit * .16);
        water(floor - unit * .08, floor + unit * .1);
        ground(grass, floor + unit * .06);
      case Place.village:
        range(floor - unit * .06, unit * .4, .5, 5, color: grass);
        row(
          'house',
          floor - unit * .05,
          .24,
          .34,
          8,
          3,
          const Color(0xffb0876a),
        );
        row('house', floor, .36, .12, 5, 14, const Color(0xffa57b62));
        ground(grass);
        path(const Color(0xffb59a78));
      case Place.city:
        skyline(floor - unit * .04, unit * .95, .58, 3);
        skyline(floor, unit * .66, .26, 8);
        ground(const Color(0xff555a68));
      case Place.street:
        skyline(floor - unit * .06, unit * .6, .55, 6);
        _facades();
        ground(const Color(0xff6c665f), floor - unit * .02);
        _cobbles();
      case Place.castle:
        range(floor - unit * .06, unit * .5, .58, 7, sharp: true, color: stone);
        for (final (x, s, far) in [
          (.42, .4, .3),
          (.56, .52, .26),
          (.68, .36, .3),
        ]) {
          plant('tower', w * x, floor, s, light.away(light.dim(stone), far));
        }
        range(floor + unit * .04, unit * .26, .16, 12, color: grass);
        ground(grass, floor + unit * .03);
        path(const Color(0xff9a8b78));
      case Place.garden:
        row('tree', floor - unit * .04, .4, .42, 8, 6, leaf);
        range(floor + unit * .02, unit * .1, .2, 9, color: leaf);
        ground(grass, floor);
        path(const Color(0xffcfb894));
        row(
          'flowers',
          floor + unit * .1,
          .8,
          .05,
          6,
          5,
          const Color(0xffcb7386),
        );
      case Place.field:
        range(floor - unit * .06, unit * .2, .55, 5, color: grass);
        row('tree', floor - unit * .05, .2, .5, 6, 8, leaf);
        ground(snow ? grass : const Color(0xffb09a55));
        row(
          'grass',
          floor + unit * .06,
          .9,
          .06,
          14,
          3,
          const Color(0xffa8954e),
        );
      case _:
        range(floor - unit * .14, unit * .5, .66, 2, color: grass);
        range(floor - unit * .04, unit * .36, .4, 7, color: grass);
        row('tree', floor - unit * .06, .2, .34, 5, 12, leaf);
        ground(grass, floor - unit * .02);
        path(const Color(0xffc3a983));
    }
  }

  void _facades() {
    const c = Color(0xff7d6455);
    for (final side in [0, 1]) {
      for (var i = 0; i < 3; i++) {
        final near = 1 - i * .3;
        final wide = w * .19 * near + 8;
        final x = side == 0 ? w * .13 * i - 8 : w - w * .13 * i - wide + 8;
        final top = floor - unit * (1.18 - i * .22);
        final box = Rect.fromLTRB(x, top, x + wide, floor + 2);
        final color = light.away(
          light.dim(shade(c, i * .1 - side * .1)),
          i * .18,
        );
        canvas
          ..drawRect(box, fill(color))
          ..drawRect(
            Rect.fromLTWH(x - 3, top - 5, wide + 6, 7),
            fill(shade(color, .14)),
          );
        for (var k = 0; k < 6; k++) {
          canvas.drawRRect(
            RRect.fromRectAndRadius(
              Rect.fromLTWH(
                x + wide * (.16 + (k % 2) * .42),
                top + unit * .12 + (k ~/ 2) * unit * .26,
                wide * .24,
                unit * .15,
              ),
              const Radius.circular(2),
            ),
            fill(
              light.lamps && k % 3 != 1
                  ? const Color(0xffffcd85)
                  : shade(color, -.36),
            ),
          );
        }
      }
    }
  }

  void _cobbles() {
    final random = math.Random(4);
    for (var i = 0; i < 70; i++) {
      final t = random.nextDouble();
      final y = floor + (h - floor) * t;
      canvas.drawOval(
        Rect.fromCenter(
          center: Offset(random.nextDouble() * w, y),
          width: 10 + 16 * t,
          height: 3 + 4 * t,
        ),
        fill(light.low.withValues(alpha: .07)),
      );
    }
  }

  void _cave() {
    final c = Color.lerp(const Color(0xff2f2a33), light.top, .25)!;
    canvas.drawRect(Offset.zero & size, fill(shade(c, -.4)));
    final mouth = Offset(w * .6, floor - unit * .3);
    canvas
      ..drawOval(
        Rect.fromCenter(center: mouth, width: unit * .9, height: unit * .8),
        Paint()
          ..shader = ui.Gradient.radial(mouth, unit * .5, [
            light.low,
            shade(c, -.2),
          ]),
      )
      ..drawRect(Rect.fromLTRB(0, floor, w, h), fill(shade(c, -.1)));
    final random = math.Random(3);
    for (var x = 0.0; x < w; x += unit * .11) {
      final long = unit * (.12 + random.nextDouble() * .34);
      canvas.drawPath(
        Path()
          ..moveTo(x - unit * .08, 0)
          ..lineTo(x + unit * .02, long)
          ..lineTo(x + unit * .12, 0)
          ..close(),
        fill(shade(c, -.12 + random.nextDouble() * .2)),
      );
    }
  }
}
