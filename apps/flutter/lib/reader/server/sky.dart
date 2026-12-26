import 'dart:math' as math;
import 'dart:ui';

import '../perch/pace.dart';
import '../perch/shapes.dart';
import '../perch/stage.dart';

typedef _Hour = (double, Color, Color, Color, double);

class HomeSky {
  HomeSky(this.now, {required this.dark}) {
    final hours = dark ? _nightHours : _dayHours;
    final hour = _hour(now);
    final next = hours.indexWhere((h) => h.$1 > hour);
    final after = hours[next], before = hours[next - 1];
    final along = smooth(seg(hour, before.$1, after.$1));
    Color blend(Color a, Color b) => Color.lerp(a, b, along)!;
    top = blend(before.$2, after.$2);
    middle = blend(before.$3, after.$3);
    low = blend(before.$4, after.$4);
    stars = mix(before.$5, after.$5, along);
  }

  final DateTime now;
  final bool dark;
  static const peak = 40.0, horizon = 128.0, clear = 176.0;
  static const besideBird = 84.0, moonRoom = 52.0, moonSize = 17.0;
  late final Color top, middle, low;
  late final double stars;

  static const _month = 29.530588853;
  static final _newMoon = DateTime.utc(2000, 1, 6, 18, 14);
  static double _hour(DateTime at) => at.hour + at.minute / 60;

  double get warmth => dark ? mix(.3, .62, stars) : mix(.22, .5, stars);
  double get moonAge =>
      now.toUtc().difference(_newMoon).inMinutes / 1440 / _month % 1;

  Offset? get sun => _place(_hour(now));
  Offset? get moon => moonlight == 0
      ? null
      : switch (_place(_hour(now) - moonAge * 24)) {
          Offset(:final dx, :final dy) => Offset(
            dx.clamp(moonRoom, frameWidth - moonRoom),
            dy,
          ),
          null => null,
        };

  double get moonlight => smooth(seg(stars, .1, .3));

  Offset? _place(double hour) {
    final along = (hour % 24 - 6) / 12;
    if (along < -.02 || along > 1.02) return null;
    final height =
        1 - math.pow(1 - math.sin(math.pi * within(along)), 2).toDouble();
    return Offset(
      _beside(mix(26, frameWidth - 26, along)),
      mix(horizon, peak, height),
    );
  }

  double _beside(double x) {
    const middle = frameWidth / 2;
    final far = (x - middle).abs() / clear;
    return middle + (x < middle ? -1 : 1) * mix(besideBird, clear, far);
  }

  static const _nightHours = <_Hour>[
    (0, Color(0xff050a1c), Color(0xff0c1636), Color(0xff161a33), 1),
    (4.6, Color(0xff060b1f), Color(0xff101a3d), Color(0xff221f3a), 1),
    (6.2, Color(0xff14224a), Color(0xff4a3c63), Color(0xff8a5648), .18),
    (8, Color(0xff123c60), Color(0xff2a648c), Color(0xff50606a), 0),
    (12, Color(0xff0e446f), Color(0xff226f9f), Color(0xff2d566b), 0),
    (16, Color(0xff154267), Color(0xff3b6786), Color(0xff6b6256), 0),
    (17.8, Color(0xff1c2f5c), Color(0xff6a4a68), Color(0xff985746), 0),
    (19.4, Color(0xff0d1637), Color(0xff2b2650), Color(0xff5a3540), .5),
    (21, Color(0xff050a1c), Color(0xff0c1636), Color(0xff161a33), 1),
    (24.1, Color(0xff050a1c), Color(0xff0c1636), Color(0xff161a33), 1),
  ];
  static const _dayHours = <_Hour>[
    (0, Color(0xff1d2958), Color(0xff6f7fb8), Color(0xffd9d3e6), 1),
    (4.6, Color(0xff243164), Color(0xff8089bd), Color(0xffe8d5dc), .9),
    (6.2, Color(0xff7f97cf), Color(0xfff0bfb0), Color(0xffffe4c2), .1),
    (8, Color(0xff8fc3ea), Color(0xffcbe5f7), Color(0xfffff0da), 0),
    (12, Color(0xff79bcee), Color(0xffbfe1f8), Color(0xffeef8ff), 0),
    (16, Color(0xff88bde6), Color(0xffd3e6f2), Color(0xfffff0d8), 0),
    (17.8, Color(0xff8397cf), Color(0xfff5bf97), Color(0xffffe2bd), 0),
    (19.4, Color(0xff39457f), Color(0xffb98dae), Color(0xffffd9c4), .5),
    (21, Color(0xff1d2958), Color(0xff6f7fb8), Color(0xffd9d3e6), 1),
    (24.1, Color(0xff1d2958), Color(0xff6f7fb8), Color(0xffd9d3e6), 1),
  ];

  static final _stars = () {
    final random = SteadyRandom(1931);
    return [
      for (var i = 0; i < 64; i++)
        (
          Offset(random.next() * frameWidth, 8 + random.next() * 300),
          .55 + random.next() * random.next() * 1.5,
          .35 + random.next() * .65,
        ),
    ];
  }();

  void paintAir(Canvas canvas, Rect all, Color ground, double shown) {
    canvas.drawRect(
      all,
      Paint()
        ..shader = Gradient.linear(
          all.topCenter,
          all.bottomCenter,
          [
            for (final color in [top, middle, low, ground])
              Color.lerp(ground, color, shown)!,
          ],
          const [.1, .52, .78, 1],
        ),
    );
  }

  Iterable<(int, (Offset, double, double))> _across(double beyond) sync* {
    yield* _stars.indexed;
    if (beyond <= 0) return;
    for (final (i, (at, size, light)) in _stars.indexed) {
      for (final aside in const [-frameWidth, frameWidth]) {
        final far = at.translate(aside, 0);
        if (far.dx > -beyond && far.dx < frameWidth + beyond) {
          yield (i, (far, size, light));
        }
      }
    }
  }

  void paintLights(Stage stage, double t, double shown, {double beyond = 0}) {
    final hidden = moon;
    if (stars > 0) {
      for (final (i, (at, size, light)) in _across(beyond)) {
        if (hidden != null && (at - hidden).distance < moonSize + 2) continue;
        final low = 1 - smooth(seg(at.dy, horizon * .5, horizon * 1.03));
        final twinkle = 1 - .3 * math.max(0, math.sin(t * 1.7 + i * 2.4));
        stage.canvas.drawCircle(
          at,
          size * .62,
          Paint()
            ..color = const Color(
              0xfffff8e6,
            ).withValues(alpha: light * low * twinkle * stars * shown),
        );
      }
    }
    if (sun case final at?) _paintSun(stage, at, shown);
    if (moon case final at?) _paintMoon(stage, at, shown * moonlight);
  }

  void _paintSun(Stage stage, Offset at, double shown) {
    final high = 1 - seg(at.dy, peak, horizon);
    final color = Color.lerp(
      const Color(0xffffb46a),
      const Color(0xfffff3cf),
      smooth(high),
    )!;
    final size = dark ? 17.0 : 19.0;
    stage
      ..glow(at.dx, at.dy, 170, 170, color, (dark ? .34 : .6) * shown)
      ..glow(at.dx, at.dy, 58, 58, color, (dark ? .62 : .8) * shown)
      ..canvas.drawCircle(
        at,
        size,
        Paint()
          ..shader = Gradient.radial(
            at,
            size,
            [
              for (final (white, clear) in const [
                (.9, 1.0),
                (.62, 1.0),
                (.2, 1.0),
                (.1, 0.0),
              ])
                Color.lerp(
                  color,
                  const Color(0xffffffff),
                  white,
                )!.withValues(alpha: clear * shown),
            ],
            const [0, .5, .93, 1],
          ),
      );
  }

  void _paintMoon(Stage stage, Offset at, double shown) {
    const size = moonSize;
    final canvas = stage.canvas;
    final light = Color.lerp(
      const Color(0xffffdfa6),
      const Color(0xfffbf6e6),
      smooth(1 - seg(at.dy, peak, horizon)),
    )!;
    stage
      ..glow(at.dx, at.dy, 96, 96, light, (dark ? .3 : .5) * shown)
      ..glow(at.dx, at.dy, 40, 40, light, (dark ? .42 : .6) * shown);
    canvas
      ..drawCircle(
        at,
        size,
        Paint()..color = top.withValues(alpha: (dark ? .7 : .3) * shown),
      )
      ..save()
      ..clipPath(_face(at, size))
      ..drawCircle(
        at,
        size,
        Paint()
          ..shader = Gradient.radial(
            at - const Offset(5, 6),
            size * 1.55,
            [
              for (final color in [
                Color.lerp(light, const Color(0xffffffff), .55)!,
                light,
                Color.lerp(light, const Color(0xffa58f78), .42)!,
              ])
                color.withValues(alpha: shown),
            ],
            const [0, .58, 1],
          ),
      );
    for (final (x, y, wide, tall) in _seas) {
      stage.glow(
        at.dx + x,
        at.dy + y,
        wide,
        tall,
        const Color(0xff857468),
        .3 * shown,
      );
    }
    canvas
      ..restore()
      ..drawCircle(
        at,
        size - .25,
        Paint()
          ..style = PaintingStyle.stroke
          ..strokeWidth = .5
          ..color = light.withValues(alpha: .35 * shown),
      );
  }

  static const _seas = [
    (-6.5, -5.5, 13.0, 10.0),
    (.5, -7.0, 11.0, 7.5),
    (-8.5, 2.5, 9.0, 12.0),
    (7.5, -2.5, 9.0, 10.0),
    (9.0, 4.5, 6.0, 7.0),
  ];

  Path _face(Offset at, double size) {
    final bulge = math.cos(moonAge * 2 * math.pi) * size;
    final bright = Path()
      ..addArc(
        Rect.fromCircle(center: at, radius: size),
        -math.pi / 2,
        moonAge < .5 ? math.pi : -math.pi,
      )
      ..close();
    final half = Path()
      ..addOval(
        Rect.fromCenter(center: at, width: bulge.abs() * 2, height: size * 2),
      );
    return Path.combine(
      bulge > 0 ? PathOperation.difference : PathOperation.union,
      bright,
      half,
    );
  }

  @override
  bool operator ==(Object other) =>
      other is HomeSky && other.now == now && other.dark == dark;

  @override
  int get hashCode => Object.hash(now, dark);
}
