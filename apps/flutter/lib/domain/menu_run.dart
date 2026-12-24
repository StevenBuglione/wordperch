import 'dart:math' as math;
import 'dart:ui';

import 'menu_drop.dart';

typedef DropPlace = ({Rect button, Rect menu, bool joined});

class DropRun {
  const DropRun(this.way, {this.from = 0, this.back = false, this.caught});
  final MenuWay way;
  final double from;
  final bool back;
  final DropCatch? caught;

  double get _whole => way.time.inMilliseconds.toDouble();

  double _when(double ms) => back ? _whole - from - ms : from + ms;

  double get lasts {
    final rest = _whole - from;
    return caught == null ? rest : math.max(rest, DropCatch.settles);
  }

  DropPose pose(double ms, DropPlace place) {
    final usual = way.pose(
      _when(ms),
      button: place.button,
      menu: place.menu,
      joined: place.joined,
    );
    return caught?.soften(usual, ms) ?? usual;
  }

  bool writes(double ms) => caught != null || way.writesAt(_when(ms));

  DropRun turned(DropRun next, double ms, DropPlace place) {
    final now = pose(ms, place);
    final start = next._nearest(now, place);
    final fresh = DropRun(next.way, from: start, back: next.back);
    const step = 4.0;
    final before = ms >= step ? pose(ms - step, place) : now;
    final after = fresh.pose(step, place);
    final here = _numbers(now), was = _numbers(before);
    final there = _numbers(fresh.pose(0, place)), then = _numbers(after);
    return DropRun(
      next.way,
      from: start,
      back: next.back,
      caught: DropCatch(
        [for (final (i, now) in here.indexed) now - there[i]],
        [
          for (final (i, now) in here.indexed)
            ((now - was[i]) - (then[i] - there[i])) / step,
        ],
      ),
    );
  }

  double _nearest(DropPose now, DropPlace place) {
    final wanted = now.body.outerRect;
    var best = 0.0, least = double.infinity;
    for (var when = 0.0; when <= _whole; when += 4) {
      final body = pose(when, place).body.outerRect;
      final gap =
          (body.width - wanted.width).abs() +
          (body.height - wanted.height).abs() +
          (body.center - wanted.center).distance;
      if (gap < least - .5) {
        best = when;
        least = gap;
      }
    }
    return best;
  }
}

class DropCatch {
  const DropCatch(this.gap, this.speed);
  final List<double> gap, speed;

  static const settles = 320.0;
  static const _grip = .021;

  DropPose soften(DropPose pose, double ms) {
    if (ms >= settles) return pose;
    final fades = math.exp(-_grip * ms);
    final ends = 1 - ms / settles;
    return _posed([
      for (final (i, usual) in _numbers(pose).indexed)
        usual + (gap[i] + (speed[i] + _grip * gap[i]) * ms) * fades * ends,
    ]);
  }
}

List<double> _numbers(DropPose pose) {
  final body = pose.body.outerRect;
  final tip = pose.tip?.outerRect;
  final point = tip?.center ?? pose.icon.middle;
  return [
    body.center.dx,
    body.center.dy,
    body.width,
    body.height,
    pose.body.tlRadiusX,
    point.dx,
    point.dy,
    tip?.width ?? 0,
    tip?.height ?? 0,
    pose.melt,
    pose.frost,
    for (final face in [pose.words, pose.icon]) ...[
      face.middle.dx,
      face.middle.dy,
      face.scale,
      face.strength,
      face.blur,
      face.bend,
    ],
    pose.glass,
  ];
}

DropPose _posed(List<double> n) {
  double size(int at) => math.max(0, n[at]);
  double share(int at) => n[at].clamp(0.0, 1.0);
  final body = Rect.fromCenter(
    center: Offset(n[0], n[1]),
    width: size(2),
    height: size(3),
  );
  final tip = Rect.fromCenter(
    center: Offset(n[5], n[6]),
    width: size(7),
    height: size(8),
  );
  DropFace face(int at) => DropFace(
    Offset(n[at], n[at + 1]),
    scale: size(at + 2),
    strength: share(at + 3),
    blur: size(at + 4),
    bend: share(at + 5),
  );
  return DropPose(
    body: RRect.fromRectAndRadius(
      body,
      Radius.circular(n[4].clamp(0.0, body.shortestSide / 2)),
    ),
    tip: tip.shortestSide < .5
        ? null
        : RRect.fromRectAndRadius(tip, Radius.circular(tip.shortestSide / 2)),
    melt: size(9),
    frost: share(10),
    words: face(11),
    icon: face(17),
    glass: share(23),
  );
}
