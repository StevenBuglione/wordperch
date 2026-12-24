import 'dart:math' as math;
import 'dart:ui';

import '../../reader/perch/pace.dart';
import '../../reader/perch/shapes.dart';
import '../../reader/perch/stage.dart';

typedef _Hour = (double, Color, Color, Color, double);

class HomeSky {
  HomeSky(
    this.now, {
    required this.dark,
    this.peak = 115,
    this.horizon = 300,
    this.clear = 0,
  }) {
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
  final double peak, horizon, clear;
  late final Color top, middle, low;
  late final double stars;

  static const _month = 29.530588853;
  static final _newMoon = DateTime.utc(2000, 1, 6, 18, 14);
  static double _hour(DateTime at) => at.hour + at.minute / 60;

  bool get night => stars > .5;
  double get warmth => dark ? mix(.3, .62, stars) : mix(.22, .5, stars);
  bool get paleInk => top.computeLuminance() < .3;
  double get moonAge =>
      now.toUtc().difference(_newMoon).inMinutes / 1440 / _month % 1;

  Offset? get sun => _place(_hour(now));
  Offset? get moon => _place(_hour(now) - moonAge * 24);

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
    if (clear == 0) return x;
    const middle = frameWidth / 2;
    final far = (x - middle).abs() / clear;
    return middle + (x - middle).sign * clear * math.sqrt(far);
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

  void paintLights(Stage stage, double t, double shown) {
    if (stars > 0) {
      for (final (i, (at, size, light)) in _stars.indexed) {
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
    if (moon case final at? when stars > .2) {
      paintMoon(stage.canvas, at, shown * stars);
    }
  }

  void _paintSun(Stage stage, Offset at, double shown) {
    final high = 1 - seg(at.dy, peak, horizon);
    final color = Color.lerp(
      const Color(0xffffb46a),
      const Color(0xfffff3cf),
      smooth(high),
    )!;
    stage
      ..glow(at.dx, at.dy, 170, 170, color, (dark ? .34 : .6) * shown)
      ..canvas.drawCircle(
        at,
        dark ? 17 : 19,
        Paint()..color = color.withValues(alpha: (dark ? .92 : 1) * shown),
      );
  }

  void paintMoon(
    Canvas canvas,
    Offset at,
    double shown, {
    double size = 17,
    bool glow = true,
    Color lit = const Color(0xfff6f3e8),
    Color shade = const Color(0x29f6f3e8),
  }) {
    final growing = moonAge < .5;
    final bulge = math.cos(moonAge * 2 * math.pi) * size;
    final disc = Rect.fromCircle(center: at, radius: size);
    final edge = Rect.fromCenter(
      center: at,
      width: bulge.abs() * 2,
      height: size * 2,
    );
    final bright = Path()
      ..addArc(disc, -math.pi / 2, growing ? math.pi : -math.pi);
    final half = Path()..addOval(edge);
    final face = Path.combine(
      bulge > 0 ? PathOperation.difference : PathOperation.union,
      bright..close(),
      half,
    );
    if (glow) {
      canvas.drawCircle(
        at,
        size + 26,
        Paint()
          ..shader = Gradient.radial(at, size + 26, [
            const Color(0xffe6ecff).withValues(alpha: .26 * shown),
            const Color(0x00e6ecff),
          ]),
      );
    }
    canvas
      ..drawCircle(
        at,
        size,
        Paint()..color = shade.withValues(alpha: shade.a * shown),
      )
      ..drawPath(face, Paint()..color = lit.withValues(alpha: shown));
  }
}
