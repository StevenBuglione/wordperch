import 'dart:math' as math;
import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

import '../../domain/edge_layout.dart';
import 'glide.dart';
import 'look.dart';

class EdgeGeometry {
  EdgeGeometry(this.size)
    : radius = math.min((size.width - 28) / 2.12, size.height / 1.88);
  final Size size;
  final double radius;
  static const depth = .40;

  Offset get root => Offset(size.width / 2, size.height - radius * .12);
  Offset get _eye => root.translate(0, -radius * 2.3);
  Offset back(Offset at) => at + (_eye - at) * depth;

  Offset at(double angle, double seat, double reach, double t, double spread) {
    final out = angle * math.pi / 180;
    final lean = (angle * .42 + 90 * .58) * math.pi / 180;
    final far = radius * reach;
    final from = root.translate(seat * radius * .26, 0);
    final bend = from + Offset(math.cos(lean), -math.sin(lean)) * far * .52;
    final foot = Offset.lerp(from, root, spread)!;
    final tip = foot + Offset(math.cos(out), -math.sin(out)) * far;
    final u = 1 - t;
    return from * (u * u) + bend * (2 * u * t) + tip * (t * t);
  }
}

class _Mesh {
  final points = <double>[];
  final colors = <int>[];
  final order = <int>[];

  int add(Offset at, Color color) {
    points
      ..add(at.dx)
      ..add(at.dy);
    colors.add(color.toARGB32());
    return colors.length - 1;
  }

  void ribbon(List<Offset> line, List<Color> shade, double wide) {
    final half = wide / 2 + .6;
    var last = -1;
    for (var i = 0; i < line.length; i++) {
      final along =
          line[math.min(i + 1, line.length - 1)] - line[math.max(i - 1, 0)];
      final far = along.distance;
      final side = far == 0
          ? Offset.zero
          : Offset(-along.dy, along.dx) / far * half;
      final clear = shade[i].withValues(alpha: 0);
      final a = add(line[i] - side, clear);
      add(line[i], shade[i]);
      add(line[i] + side, clear);
      if (last >= 0) {
        order.addAll([
          last,
          last + 1,
          a,
          last + 1,
          a,
          a + 1,
          last + 1,
          last + 2,
          a + 1,
          last + 2,
          a + 1,
          a + 2,
        ]);
      }
      last = a;
    }
  }

  void sheet(
    List<Offset> near,
    List<Offset> far,
    List<Color> front,
    List<Color> rear,
  ) {
    var last = -1;
    for (var i = 0; i < near.length; i++) {
      final a = add(near[i], front[i]);
      add(far[i], rear[i]);
      if (last >= 0) {
        order.addAll([last, last + 1, a, last + 1, a, a + 1]);
      }
      last = a;
    }
  }

  void draw(Canvas canvas) {
    if (order.isEmpty) return;
    final mesh = ui.Vertices.raw(
      ui.VertexMode.triangles,
      Float32List.fromList(points),
      colors: Int32List.fromList(colors),
      indices: Uint16List.fromList(order),
    );
    canvas.drawVertices(mesh, BlendMode.dst, Paint());
    mesh.dispose();
  }
}

class EdgePainter extends CustomPainter {
  EdgePainter(
    this.geometry,
    this.layout,
    this.fan,
    this.glide,
    this.look, {
    required this.spread,
    required this.shown,
    required this.open,
    required this.runs,
    required this.scaler,
    this.stirred,
    this.stir = 0,
  });
  final EdgeGeometry geometry;
  final EdgeLayout layout;
  final EdgeFan fan;
  final Glide<Object> glide;
  final StageLook look;
  final double spread, shown, open, stir;
  final int? stirred;
  final List<EdgeRun> runs;
  final TextScaler scaler;

  static const _bends = 7;

  @override
  void paint(Canvas canvas, Size size) {
    if (shown <= 0) return;
    _shadow(canvas);
    final mesh = _Mesh();
    _board(mesh, 90 + 86 * spread, -.62);
    _board(mesh, 90 - 86 * spread, .62);
    final all = fan.angles.length;
    final turns = [for (var i = 0; i < all; i++) i]
      ..sort(
        (a, b) =>
            (fan.angles[b] - 90).abs().compareTo((fan.angles[a] - 90).abs()),
      );
    for (final i in turns) {
      _leaf(mesh, i, i / math.max(1, all - 1) - .5);
    }
    if (shown < 1) {
      canvas.saveLayer(null, Paint()..color = Color.fromRGBO(0, 0, 0, shown));
    }
    mesh.draw(canvas);
    if (shown < 1) canvas.restore();
    _glow(canvas);
    if (fan.unread > 0 && fan.count > 0) _ribbon(canvas);
    _numbers(canvas);
  }

  void _shadow(Canvas canvas) {
    final root = geometry.root, r = geometry.radius;
    canvas.drawOval(
      Rect.fromCenter(
        center: root.translate(0, r * .05),
        width: r * (.6 + 1.5 * spread),
        height: r * .22,
      ),
      Paint()
        ..color = Colors.black.withValues(
          alpha: (look.paper ? .20 : .62) * shown,
        )
        ..maskFilter = MaskFilter.blur(BlurStyle.normal, r * .07),
    );
  }

  List<Offset> _line(double angle, double seat, double reach) => [
    for (var k = 0; k < _bends; k++)
      geometry.at(angle, seat, reach, k / (_bends - 1), spread),
  ];

  void _board(_Mesh mesh, double angle, double seat) {
    const bends = 25;
    final near = [
      for (var k = 0; k < bends; k++)
        geometry.at(angle, seat, 1.07, k / (bends - 1), spread),
    ];
    final far = [for (final at in near) geometry.back(at)];
    final dark = Color.lerp(look.board, Colors.black, .66)!;
    final lit = Color.lerp(look.boardEdge, Colors.white, .16)!;
    final shade = [
      for (var k = 0; k < bends; k++)
        Color.lerp(dark, look.board, k / (bends - 1))!,
    ];
    final edge = [
      for (var k = 0; k < bends; k++)
        Color.lerp(
          Color.lerp(look.board, Colors.black, .3),
          lit,
          math.pow(k / (bends - 1), 1.4).toDouble(),
        )!,
    ];
    mesh
      ..sheet(near, far, shade, shade)
      ..ribbon([near.last, far.last], [lit, look.board], 1.6)
      ..ribbon(near, edge, 3.6);
  }

  double _noise(int i) {
    final x = math.sin(i * 127.1 + 3.7) * 43758.5453;
    return x - x.floorToDouble();
  }

  void _leaf(_Mesh mesh, int i, double seat) {
    final read = i < fan.count;
    final a = read ? glide.of((0, i)) : 0.0;
    final b = read ? glide.of((1, i)) : 0.0;
    final near = read ? glide.of((2, i), 1) : 0.0;
    final lit = math.max(a, b);
    final bright = lit * (.30 + .70 * near);
    final moved = stirred != null && read && layout.slices[i].chapter == stirred
        ? .5 + .5 * math.sin((stir * 2 - i * .11) * 2 * math.pi)
        : 0.0;
    final angle = fan.angles[i];
    final reach =
        (read ? 1 : .985) +
        (_noise(i * 3) - .5) * .012 +
        .10 * bright * spread +
        .03 * moved;
    final line = _line(angle, seat, reach);
    final back = [for (final at in line) geometry.back(at)];
    final flat = math.cos(angle * math.pi / 180).abs();
    var tone = Color.lerp(
      look.leafDark,
      look.leaf,
      ((read ? .46 : .06) + .40 * flat + .07 * _noise(i) + .22 * moved).clamp(
        0.0,
        1.0,
      ),
    )!;
    final both = a > 0 && b > 0;
    final hue = both
        ? Color.lerp(look.glowFirst, look.glowSecond, .5)!
        : b > a
        ? look.glowSecond
        : look.glowFirst;
    tone = Color.lerp(tone, hue, bright * .86)!;
    final deep = Color.lerp(tone, look.leafDeep, .84)!;
    final light = Color.lerp(tone, Colors.white, look.paper ? .10 : .18)!;
    final front = <Color>[], rear = <Color>[], edge = <Color>[];
    final rim = Color.lerp(
      Color.lerp(look.rimDark, look.rim, .3 + .5 * _noise(i * 7))!,
      Color.lerp(hue, Colors.white, look.paper ? .05 : .52),
      math.max(bright, moved * .5),
    )!;
    for (var k = 0; k < _bends; k++) {
      final t = k / (_bends - 1);
      final own = both && k < _bends / 2
          ? Color.lerp(tone, look.glowSecond, .4 * near)!
          : tone;
      final color = t < .5
          ? Color.lerp(deep, own, math.pow(t * 2, 1.25).toDouble())!
          : Color.lerp(own, light, (t - .5) * 2 * bright)!;
      front.add(color);
      rear.add(Color.lerp(color, look.leafDeep, look.paper ? .10 : .26)!);
      edge.add(
        rim.withValues(alpha: (.06 + (bright > 0 ? .94 : .66) * t).clamp(0, 1)),
      );
    }
    mesh
      ..sheet(line, back, front, rear)
      ..ribbon(
        [line.last, back.last],
        [
          rim.withValues(alpha: .42 + .5 * bright),
          rim.withValues(alpha: .22 + .5 * bright),
        ],
        .7 + .5 * bright,
      )
      ..ribbon(line, edge, .8 + .6 * bright);
  }

  void _ribbon(Canvas canvas) {
    final all = fan.angles.length;
    final seen = shown * ((spread - .7) / .3).clamp(0.0, 1.0);
    if (seen <= 0) return;
    final angle = (fan.angles[fan.count - 1] + fan.angles[fan.count]) / 2;
    final seat = (fan.count - .5) / math.max(1, all - 1) - .5;
    final from = geometry.at(angle, seat, 1, .74, spread);
    final r = geometry.radius, half = r * .026;
    final fall = math.min(r * .46, geometry.root.dy + r * .06 - from.dy);
    Offset at(double t, double side) =>
        from.translate(side * half + math.sin(t * 2.7) * r * .022, fall * t);
    final path = Path()..moveTo(at(0, -1).dx, at(0, -1).dy);
    for (var k = 1; k <= 12; k++) {
      final next = at(k / 12, -1);
      path.lineTo(next.dx, next.dy);
    }
    final notch = at(1, 0).translate(0, -half * 1.1);
    path.lineTo(notch.dx, notch.dy);
    for (var k = 12; k >= 0; k--) {
      final next = at(k / 12, 1);
      path.lineTo(next.dx, next.dy);
    }
    path.close();
    canvas
      ..drawPath(
        path.shift(Offset(r * .014, r * .012)),
        Paint()
          ..color = Colors.black.withValues(
            alpha: (look.paper ? .22 : .5) * seen,
          )
          ..maskFilter = MaskFilter.blur(BlurStyle.normal, r * .014),
      )
      ..drawPath(
        path,
        Paint()
          ..shader = ui.Gradient.linear(
            from,
            at(1, 0),
            [
              Color.lerp(
                look.boardEdge,
                Colors.black,
                .45,
              )!.withValues(alpha: seen),
              Color.lerp(
                look.boardEdge,
                Colors.white,
                .10,
              )!.withValues(alpha: seen),
              look.boardEdge.withValues(alpha: seen),
            ],
            const [0, .3, 1],
          ),
      );
  }

  void _glow(Canvas canvas) {
    if (look.paper) return;
    for (final run in runs) {
      final i = run.at.round();
      final near = glide.of((2, i), 1);
      final much =
          math.max(glide.of((0, i)), glide.of((1, i))) * near * spread * shown;
      if (much <= .02) continue;
      final mid = geometry.at(fan.angles[i], 0, 1.02, .82, spread);
      final center = Offset.lerp(mid, geometry.back(mid), .4)!;
      final wide = geometry.radius * (.42 + .22 * open);
      canvas.drawCircle(
        center,
        wide,
        Paint()
          ..blendMode = BlendMode.plus
          ..shader = ui.Gradient.radial(center, wide, [
            look.glowFirst.withValues(alpha: .15 * much),
            look.glowFirst.withValues(alpha: 0),
          ]),
      );
    }
  }

  void _numbers(Canvas canvas) {
    final clear = shown * (1 - open) * ((spread - .82) / .18).clamp(0.0, 1.0);
    if (clear <= .01) return;
    final taken = <Rect>[];
    final ranked = [...runs]
      ..sort(
        (a, b) => (b.much * (1 + b.last - b.first)).compareTo(
          a.much * (1 + a.last - a.first),
        ),
      );
    for (final run in ranked) {
      final angle = fan.angles[run.at.round()];
      final tip = geometry.back(geometry.at(angle, 0, 1.12, 1, spread));
      final painter = TextPainter(
        text: TextSpan(
          text: run.first == run.last
              ? '${run.first}'
              : '${run.first}–${run.last}',
          style: look.name(look.first.withValues(alpha: clear), 17),
        ),
        textDirection: TextDirection.ltr,
        textScaler: scaler.clamp(maxScaleFactor: 1.5),
      )..layout();
      final way = angle * math.pi / 180;
      final center =
          tip +
          Offset(
            math.cos(way) * (painter.width / 2 + 10),
            -painter.height / 2 - 5,
          );
      final box = Rect.fromCenter(
        center: center,
        width: painter.width,
        height: painter.height,
      );
      if (taken.every((other) => !other.inflate(5).overlaps(box))) {
        taken.add(box);
        painter.paint(canvas, box.topLeft);
      }
      painter.dispose();
    }
  }

  @override
  bool shouldRepaint(EdgePainter old) => true;
}
