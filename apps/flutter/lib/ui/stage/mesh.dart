import 'dart:math' as math;
import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

class StageMesh {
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

  void _join(int from, int to) =>
      order.addAll([from, from + 1, to, from + 1, to, to + 1]);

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
        _join(last, a);
        _join(last + 1, a + 1);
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
        _join(last, a);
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
