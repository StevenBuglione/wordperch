import 'dart:math' as math;
import 'dart:ui';

import '../opening.dart';
import '../pace.dart';
import '../shapes.dart';
import '../stage.dart';

class BirdOfPaper extends Opening {
  const BirdOfPaper();
  @override
  String get id => 'paper';
  @override
  Entry get entry => const Entry(birdFades: (2.12, 2.5), flash: 2.4, dip: 2.2);

  static final _folds = _cut(birdCorners);

  static List<List<Offset>> _cut(List<Offset> outline) {
    double side(Offset a, Offset b, Offset c) =>
        (b.dx - a.dx) * (c.dy - a.dy) - (b.dy - a.dy) * (c.dx - a.dx);
    final left = [...outline], folds = <List<Offset>>[];
    for (var tries = 0; left.length > 3 && tries < 400; tries++) {
      for (var i = 0; i < left.length; i++) {
        final a = left[(i + left.length - 1) % left.length];
        final b = left[i], c = left[(i + 1) % left.length];
        if (side(a, b, c) <= 0) continue;
        if (left.any(
          (e) =>
              e != a &&
              e != b &&
              e != c &&
              side(a, b, e) >= 0 &&
              side(b, c, e) >= 0 &&
              side(c, a, e) >= 0,
        )) {
          continue;
        }
        folds.add([a, b, c]);
        left.removeAt(i);
        break;
      }
    }
    return folds..add(left);
  }

  @override
  void beforeBird(Stage stage, double t) {
    final lift = out(seg(t, .42, 1.15));
    final height = perchY - 20 - 150 * lift;
    _sheet(stage, t, height, lift);
    if (t > 1.18) _pieces(stage, t, height);
  }

  Color _tone(Stage stage, double light) =>
      Color.lerp(stage.palette.paper[1], stage.palette.paper[0], light)!;

  void _sheet(Stage stage, double t, double height, double lift) {
    final burst = seg(t, 1.2, 1.3);
    if (t <= .4 || burst >= 1) return;
    final canvas = stage.canvas;
    final flat = mix(.15, 1, smooth(seg(t, .42, .8)));
    final shown = seg(t, .4, .5) * (1 - burst), size = 1 - burst * .4;
    final first = inOut(seg(t, .72, 1.02));
    final second = inOut(seg(t, .96, 1.24));
    void fold(Offset a, Offset b, Offset c, double light) => canvas.drawPath(
      Path()..addPolygon([a, b, c], true),
      Paint()..color = _tone(stage, light).withValues(alpha: shown),
    );
    canvas
      ..save()
      ..translate(perchX, height)
      ..rotate(mix(-1.2, 0, lift) + .12 * math.sin(t * 5))
      ..scale(flat * size, size);
    const a = Offset(-46, -60), b = Offset(46, -60);
    const c = Offset(46, 60), d = Offset(-46, 60);
    if (second <= 0) {
      fold(a, d, c, .94);
      fold(
        a,
        b * math.cos(math.pi * first),
        c,
        first > .5 ? .55 + .3 * first : 1 - first * .8,
      );
    } else {
      final along = d / d.distance;
      final across = Offset(-along.dy, along.dx);
      final reach = a.dx * along.dx + a.dy * along.dy;
      final off = a.dx * across.dx + a.dy * across.dy;
      final folded =
          along * reach + across * (off * math.cos(math.pi * second));
      fold(Offset.zero, d, c, .94);
      fold(Offset.zero, d, folded, second > .5 ? .72 : 1 - second * .9);
    }
    canvas.restore();
  }

  void _pieces(Stage stage, double t, double height) {
    final canvas = stage.canvas;
    final leaving = 1 - smooth(seg(t, 2.25, 2.5));
    if (leaving <= 0) return;
    final from = 774 - (perchY - height) / logoScale;
    stage.onLogo(() {
      for (final (i, piece) in _folds.indexed) {
        final middle = (piece[0] + piece[1] + piece[2]) / 3;
        final wait = (1 - seg(middle.dy, 280, 749)) * .3 + (i % 3) * .04;
        final there = out(seg(t, 1.2 + wait, 1.72 + wait));
        if (there <= 0) continue;
        final spin = math.cos((1 - there) * math.pi * (2.5 + i % 2));
        final arc = math.sin(math.pi * there), size = mix(.5, 1, there);
        final light = .3 + .7 * math.sin(i * 2.39 + .6).abs();
        final color = _tone(
          stage,
          mix(light, .55 + .45 * light, smooth(there)),
        ).withValues(alpha: leaving * within(there * 6));
        final shape = Path()
          ..addPolygon([for (final corner in piece) corner - middle], true);
        canvas
          ..save()
          ..translate(
            mix(516, middle.dx, there) + arc * (i.isOdd ? 120 : -120),
            mix(from, middle.dy, there) - arc * 70,
          )
          ..rotate((1 - there) * (i.isOdd ? 2.4 : -2.4))
          ..scale(size * (spin.abs() < .08 ? .08 : spin), size)
          ..drawPath(shape, Paint()..color = color)
          ..drawPath(
            shape,
            Paint()
              ..color = color
              ..style = PaintingStyle.stroke
              ..strokeWidth = 1.2,
          )
          ..restore();
      }
    });
  }
}
