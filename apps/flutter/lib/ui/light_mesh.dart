import 'dart:math' as math;
import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:flutter/foundation.dart';
import 'package:flutter/widgets.dart';

typedef LightLayer = Color Function(Offset place);

class LightMesh {
  LightMesh(this.size);
  final Size size;
  final _layers = <LightLayer>[];

  static const _across = 24, _down = 48;

  void fall(List<Color> colors, List<double> stops) =>
      _layers.add((place) => _between(colors, stops, place.dy / size.height));

  void glow(Offset center, double radius, List<Color> colors, List<double> at) {
    final middle = Offset(center.dx * size.width, center.dy * size.height);
    final reach = radius * size.shortestSide;
    _layers.add(
      (place) => _between(colors, at, (place - middle).distance / reach),
    );
  }

  void flat(Color color) => _layers.add((_) => color);

  static Color _between(List<Color> colors, List<double> stops, double at) {
    if (at <= stops.first) return colors.first;
    if (at >= stops.last) return colors.last;
    final next = stops.indexWhere((stop) => stop > at);
    final from = stops[next - 1];
    return Color.lerp(
      colors[next - 1],
      colors[next],
      (at - from) / (stops[next] - from),
    )!;
  }

  int _through(Offset place) {
    var (red, green, blue, clear) = (0.0, 0.0, 0.0, 1.0);
    for (final layer in _layers) {
      final color = layer(place), left = 1 - color.a;
      red = red * left + color.r * color.a;
      green = green * left + color.g * color.a;
      blue = blue * left + color.b * color.a;
      clear *= left;
    }
    final solid = math.max(1 - clear, 1e-6);
    return Color.from(
      alpha: 1 - clear,
      red: red / solid,
      green: green / solid,
      blue: blue / solid,
    ).toARGB32();
  }

  void paint(Canvas canvas) {
    const wide = _across + 1, many = wide * (_down + 1);
    final places = Float32List(many * 2), colors = Int32List(many);
    for (var i = 0; i < many; i++) {
      final place = Offset(
        size.width * (i % wide) / _across,
        size.height * (i ~/ wide) / _down,
      );
      places[i * 2] = place.dx;
      places[i * 2 + 1] = place.dy;
      colors[i] = _through(place);
    }
    final corners = Uint16List.fromList([
      for (var y = 0; y < _down; y++)
        for (var x = 0; x < _across; x++)
          for (final (dx, dy) in const [
            (0, 0),
            (1, 0),
            (0, 1),
            (1, 0),
            (1, 1),
            (0, 1),
          ])
            (y + dy) * wide + x + dx,
    ]);
    final mesh = ui.Vertices.raw(
      ui.VertexMode.triangles,
      places,
      colors: colors,
      indices: corners,
    );
    canvas.drawVertices(mesh, BlendMode.dst, Paint());
    mesh.dispose();
  }
}

class LightFall extends StatelessWidget {
  const LightFall(this.colors, this.stops, {this.child, super.key});
  final List<Color> colors;
  final List<double> stops;
  final Widget? child;

  @override
  Widget build(BuildContext context) =>
      CustomPaint(foregroundPainter: _FallPainter(colors, stops), child: child);
}

class _FallPainter extends CustomPainter {
  _FallPainter(this.colors, this.stops);
  final List<Color> colors;
  final List<double> stops;

  @override
  void paint(Canvas canvas, Size size) =>
      (LightMesh(size)..fall(colors, stops)).paint(canvas);

  @override
  bool shouldRepaint(_FallPainter old) =>
      !listEquals(old.colors, colors) || !listEquals(old.stops, stops);
}
