import 'dart:math' as math;
import 'dart:ui';

import '../opening.dart';
import '../pace.dart';
import '../shapes.dart';
import '../stage.dart';

class PopUpBook extends Opening {
  const PopUpBook();
  @override
  String get id => 'popup';
  @override
  Entry get entry => const Entry(dip: 1.2, pagesFlutter: false);

  @override
  Pose? pose(double t) {
    if (t >= 2.4) return null;
    final up = t < 1 ? 0.0 : spring(t - 1, 10);
    return Pose(
      shown: seg(t, 1.01, 1.07),
      tall: math.max(.02, up),
      lean: (1 - up) * .5,
    );
  }

  static final _hills = Path()
    ..moveTo(-345, -30)
    ..quadraticBezierTo(-250, -215, -120, -120)
    ..quadraticBezierTo(0, -250, 130, -130)
    ..quadraticBezierTo(250, -230, 345, -30)
    ..quadraticBezierTo(170, -70, 0, 4)
    ..quadraticBezierTo(-170, -70, -345, -30);

  static Path _cloud(double x, double y, double wide) {
    final shape = Path();
    for (final (across, down, size) in const [
      (-.5, .0, .26),
      (-.16, -.16, .36),
      (.24, -.06, .31),
      (.54, .03, .2),
    ]) {
      shape.addOval(
        Rect.fromCircle(
          center: Offset(x + across * wide, y + down * wide),
          radius: size * wide,
        ),
      );
    }
    return shape;
  }

  static Path _pine(double x, double tall) {
    final shape = Path()
      ..addRect(Rect.fromLTWH(x - 5, -tall * .14, 10, tall * .16));
    for (var i = 0; i < 3; i++) {
      final half = tall * (.3 - i * .065), y = -tall * (.12 + i * .26);
      shape.addPolygon([
        Offset(x - half, y),
        Offset(x, y - tall * .44),
        Offset(x + half, y),
      ], true);
    }
    return shape;
  }

  static final _clouds = [_cloud(-235, -410, 96), _cloud(250, -500, 80)];
  static final _farPines = [_pine(-262, 210), _pine(300, 230)];
  static final _nearPines = [_pine(-180, 150), _pine(232, 170)];

  void _layer(
    Stage stage,
    double t,
    double from,
    double until,
    void Function(Canvas canvas, double shown) draw,
  ) {
    if (t < from) return;
    final up = spring(t - from, 10, 5.5);
    final down = inOut(seg(t, until, until + .42));
    final tall = up * (1 - down);
    if (tall < .01) return;
    final canvas = stage.canvas;
    stage.onLogo(() {
      canvas
        ..clipPath(aboveBook)
        ..translate(516, 756)
        ..scale(1, tall);
      stage.lean((1 - up) * .4);
      draw(canvas, seg(t, from, from + .06) * (1 - seg(down, .75, 1)));
    });
  }

  @override
  void behindBook(Stage stage, double t) {
    final palette = stage.palette;
    Paint ink(Color color, double shown) =>
        Paint()..color = color.withValues(alpha: shown);
    _layer(stage, t, .62, 2.5, (canvas, shown) {
      final sun = Paint()
        ..color = Color.fromRGBO(0, 0, 0, shown)
        ..shader = Gradient.radial(
          const Offset(0, -330),
          235,
          [palette.sun[0], palette.sun[0], palette.sun[1]],
          const [0, 20 / 235, 1],
        );
      canvas
        ..drawCircle(const Offset(0, -330), 225, sun)
        ..drawRect(const Rect.fromLTWH(-9, -120, 18, 124), sun);
    });
    _layer(stage, t, .74, 2.42, (canvas, shown) {
      canvas.drawPath(_hills, ink(palette.hills[0], shown));
      final (face, shade) = palette.cloud;
      for (final cloud in _clouds) {
        canvas
          ..drawPath(
            cloud,
            ink(shade, shade.a * shown)
              ..maskFilter = const MaskFilter.blur(BlurStyle.normal, 9),
          )
          ..drawPath(cloud, ink(face, shown));
      }
    });
    _layer(stage, t, .86, 2.34, (canvas, shown) {
      for (final pine in _farPines) {
        canvas.drawPath(pine, ink(palette.hills[1], shown));
      }
      for (final pine in _nearPines) {
        canvas.drawPath(pine, ink(palette.hills[2], shown));
      }
    });
  }

  @override
  void afterBird(Stage stage, double t) => stage.puff(t, .6, 18);
}
