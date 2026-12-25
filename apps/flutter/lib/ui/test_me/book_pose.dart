import 'dart:math' as math;
import 'dart:ui';

import 'package:flutter/widgets.dart' show Matrix4;

typedef Solid = ({double x, double y, double z});

class BookPose {
  const BookPose({
    required this.centre,
    required this.scale,
    this.focus = (x: 0, y: 0, z: 0),
    this.yaw = 0,
    this.pitch = 0,
    this.roll = 0,
    this.hinge = 0,
    this.lens = 1500,
    this.dusk = 0,
    this.falls = .3,
    this.light = 1,
  });

  final Offset centre;
  final double scale, yaw, pitch, roll, hinge, lens, dusk, falls, light;
  final Solid focus;

  static BookPose lerp(BookPose a, BookPose b, double t) {
    double mid(double from, double to) => from + (to - from) * t;
    final turns = (a.yaw - b.yaw).abs() > .5 && t > 0 && t < 1;
    final early = turns ? 1 - (1 - t) * (1 - t) : t;
    final grown = !turns
        ? t
        : b.scale > a.scale
        ? t * t
        : early;
    final turned = turns && b.scale > a.scale ? early : t;
    return BookPose(
      centre: a.centre + (b.centre - a.centre) * t,
      scale: a.scale * math.pow(b.scale / a.scale, grown),
      focus: (
        x: mid(a.focus.x, b.focus.x),
        y: mid(a.focus.y, b.focus.y),
        z: mid(a.focus.z, b.focus.z),
      ),
      yaw: a.yaw + (b.yaw - a.yaw) * turned,
      pitch: mid(a.pitch, b.pitch),
      roll: mid(a.roll, b.roll),
      hinge: mid(a.hinge, b.hinge),
      lens: mid(a.lens, b.lens),
      dusk: mid(a.dusk, b.dusk),
      falls: mid(a.falls, b.falls),
      light: mid(a.light, b.light),
    );
  }

  BookPose moved(Offset by) => BookPose(
    centre: centre + by,
    scale: scale,
    focus: focus,
    yaw: yaw,
    pitch: pitch,
    roll: roll,
    hinge: hinge,
    lens: lens,
    dusk: dusk,
    falls: falls,
    light: light,
  );
}

class BookSpace {
  BookSpace(this.pose)
    : _cy = math.cos(pose.yaw),
      _sy = math.sin(pose.yaw),
      _cp = math.cos(pose.pitch),
      _sp = math.sin(pose.pitch),
      _cr = math.cos(pose.roll),
      _sr = math.sin(pose.roll);

  final BookPose pose;
  final double _cy, _sy, _cp, _sp, _cr, _sr;
  double px = 0, py = 0;

  void put(double x, double y, double z) {
    final ox = x - pose.focus.x, oy = y - pose.focus.y, oz = z - pose.focus.z;
    final tx = ox * _cy + oz * _sy, tz = oz * _cy - ox * _sy;
    final uy = oy * _cp + tz * _sp, uz = tz * _cp - oy * _sp;
    final near = pose.lens / math.max(60, pose.lens - uz * pose.scale);
    final size = pose.scale * near;
    px = pose.centre.dx + (tx * _cr - uy * _sr) * size;
    py = pose.centre.dy + (tx * _sr + uy * _cr) * size;
  }

  Offset at(double x, double y, double z) {
    put(x, y, z);
    return Offset(px, py);
  }

  double nearAt(double x, double y, double z) {
    final ox = x - pose.focus.x, oy = y - pose.focus.y, oz = z - pose.focus.z;
    final tz = oz * _cy - ox * _sy;
    final uz = tz * _cp - oy * _sp;
    return pose.scale * pose.lens / math.max(60, pose.lens - uz * pose.scale);
  }

  static bool faces(List<Offset> quad) {
    final across = quad[1] - quad[0], down = quad[3] - quad[0];
    return across.dx * down.dy - across.dy * down.dx > 1;
  }

  static Matrix4 onto(Size size, List<Offset> quad) {
    final [a, b, c, d] = quad;
    final bend = a - b + c - d;
    final right = b - c, foot = d - c;
    final whole = right.dx * foot.dy - foot.dx * right.dy;
    final g = (bend.dx * foot.dy - foot.dx * bend.dy) / whole;
    final h = (right.dx * bend.dy - bend.dx * right.dy) / whole;
    final w = size.width, t = size.height;
    return Matrix4.identity()
      ..setEntry(0, 0, (b.dx - a.dx + g * b.dx) / w)
      ..setEntry(0, 1, (d.dx - a.dx + h * d.dx) / t)
      ..setEntry(0, 3, a.dx)
      ..setEntry(1, 0, (b.dy - a.dy + g * b.dy) / w)
      ..setEntry(1, 1, (d.dy - a.dy + h * d.dy) / t)
      ..setEntry(1, 3, a.dy)
      ..setEntry(3, 0, g / w)
      ..setEntry(3, 1, h / t);
  }

  static Matrix4 leaf({
    required Offset centre,
    required Offset pivot,
    double turn = 0,
    double tip = 0,
    double size = 1,
    double lean = 0,
  }) => Matrix4.identity()
    ..translateByDouble(centre.dx, centre.dy, 0, 1)
    ..setEntry(3, 2, -1 / 1400)
    ..rotateX(tip)
    ..rotateY(turn)
    ..rotateZ(lean)
    ..scaleByDouble(size, size, 1, 1)
    ..translateByDouble(-pivot.dx, -pivot.dy, 0, 1);
}
