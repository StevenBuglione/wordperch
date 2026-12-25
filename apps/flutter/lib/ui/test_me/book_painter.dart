import 'dart:math' as math;
import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

import '../tones.dart';
import 'book_look.dart';
import 'book_pose.dart';

enum BookPart { behind, front }

class Parting {
  const Parting(this.at, this.wide, {this.reach = .1});
  final double at, wide, reach;
}

const paperLit = Color(0xffefe5d2), paperDim = Color(0xffc3b69e);

class BookPainter extends CustomPainter {
  BookPainter(
    this.look, {
    required this.pose,
    required this.part,
    required super.repaint,
    this.partings = _none,
  });
  final BookLook look;
  final BookPose Function() pose;
  final BookPart part;
  final List<Parting> Function() partings;

  static List<Parting> _none() => const [];
  static const _read = 340, _ahead = 46, _pages = _read + _ahead;
  static const _over = [0.0, .3, .6, .85, 1.0];
  static const _down = [
    0.0,
    .006,
    .014,
    .024,
    .036,
    .052,
    .075,
    .11,
    .17,
    .3,
    .55,
    1.0,
  ];

  @override
  void paint(Canvas canvas, Size size) {
    final space = BookSpace(pose());
    if (part == BookPart.behind) {
      _shadow(canvas, space);
      _block(canvas, space, partings());
      if (space.pose.hinge < -.02) _firstPage(canvas, space);
    } else {
      _cover(canvas, space, partings());
    }
  }

  double _shift(double u, List<Parting> partings, double amount) {
    var by = 0.0;
    for (final p in partings) {
      if (p.wide <= 0) continue;
      final away = u - p.at;
      final give = p.wide * .5 + .11;
      by += away.sign * .5 * p.wide * math.exp(-away.abs() / give) * amount;
    }
    return by;
  }

  void _shadow(Canvas canvas, BookSpace space) {
    final h = look.tall / 2, d = look.deep / 2;
    if (space.pose.scale > 900) return;
    final corners = [
      space.at(-.5, -h, -d),
      space.at(.5, -h, -d),
      space.at(.5, h, -d),
      space.at(-.5, h, -d),
    ];
    final middle = corners.reduce((a, b) => a + b) / 4;
    const grow = 1 / (1 - 2 * BookLook.shadeEdge);
    final by = Offset(0, space.pose.scale * .07);
    final wide = look.shade.width.toDouble(), tall = look.shade.height * 1.0;
    canvas.drawVertices(
      ui.Vertices(
        VertexMode.triangleFan,
        [for (final c in corners) middle + (c - middle) * grow + by],
        textureCoordinates: [
          Offset.zero,
          Offset(wide, 0),
          Offset(wide, tall),
          Offset(0, tall),
        ],
      ),
      BlendMode.src,
      Paint()
        ..shader = ui.ImageShader(
          look.shade,
          TileMode.clamp,
          TileMode.clamp,
          Matrix4.identity().storage,
          filterQuality: FilterQuality.low,
        ),
    );
  }

  void _block(Canvas canvas, BookSpace space, List<Parting> partings) {
    final rows = _over.length + _down.length;
    const columns = _pages + 2;
    final points = Float32List(
      (columns + 2) * 2 * rows * 2 + _gapFloats(partings),
    );
    final colors = Int32List(points.length ~/ 2);
    final order = <int>[];
    final h = look.tall / 2, d = look.deep;
    final pose = space.pose;
    final place = look.place.clamp(.02, .98);
    final wide = d * pose.scale * place / _read;
    final contrast = (wide / 1.6).clamp(.12, 1.0);
    var v = 0;

    void column(double u, double over, Color color, double unread) {
      final cr = color.r, cg = color.g, cb = color.b;
      for (var row = 0; row < rows; row++) {
        final top = row < _over.length;
        final along = top ? _over[row] : _down[row - _over.length];
        final amount = top
            ? along
            : math.exp(-along * along / (2 * _reach(partings))) * .8 + .2;
        final z = d / 2 - (u + _shift(u, partings, amount)) * d;
        final x = top ? -.5 + (1 + over) * along : .5 + over;
        final y = top ? -h - over : -h - over + along * (2 * h + 2 * over);
        space.put(x, y, z);
        points[v * 2] = space.px;
        points[v * 2 + 1] = space.py;
        var light = top
            ? .34 + .66 * along
            : (1 - pose.falls * (1 - math.exp(-along * 9))) * .9;
        light *= pose.light * (1 - unread * pose.dusk);
        colors[v] = _packed(
          cr * light,
          cg * light * (.9 + .1 * light),
          cb * light * (.74 + .26 * light),
        );
        v++;
      }
    }

    void band(
      double from,
      double to,
      double over,
      Color a,
      Color b,
      double unread, {
      double? lip,
    }) {
      final first = v;
      column(from, lip ?? over, a, unread);
      column(to, over, b, unread);
      for (var row = 0; row < rows - 1; row++) {
        final p = first + row, q = p + rows;
        order.addAll([p, p + 1, q, q, q + 1, p + 1]);
      }
    }

    final edge = look.cloth(.36), dark = look.cloth(.22);
    final thick = BookLook.board / d;
    band(1, 1.001, BookLook.over, dark, dark, 0, lip: 0);
    band(1, 1 + thick, BookLook.over, dark, edge, 0);
    for (var i = 0; i < _pages; i++) {
      double at(int n) => n <= _read
          ? place * n / _read
          : place + (1 - place) * (n - _read) / _ahead;
      final from = at(i), to = at(i + 1);
      final marked = i < _read && i >= _read - 3;
      final seed = BookLook.grain(i);
      final rich = 1 - contrast * (.04 + .26 * seed * seed);
      final opens =
          wide > 1.4 &&
          i < _read &&
          look.starts.any((s) => s > from && s <= to);
      final base = marked
          ? gold
          : Color.lerp(paperDim, paperLit, (opens ? .05 : rich).clamp(0, 1))!;
      final low = marked ? gold : Color.lerp(base, paperDim, .34 * contrast)!;
      band(from, to, marked ? .004 : 0, base, low, i < _read ? 0 : 1);
    }
    for (final parting in partings) {
      if (parting.wide > .0005) {
        v = _gap(space, parting, partings, points, colors, order, v);
      }
    }
    band(0, .001, 0, dark, dark, 0, lip: BookLook.over);
    band(-thick, .004, BookLook.over, edge, dark, 0);
    canvas.drawVertices(
      ui.Vertices.raw(
        VertexMode.triangles,
        points,
        colors: colors,
        indices: Uint16List.fromList(order),
      ),
      BlendMode.dst,
      Paint(),
    );
  }

  double _reach(List<Parting> partings) {
    final reach = partings.isEmpty ? .1 : partings.first.reach;
    return reach * reach;
  }

  int _gapFloats(List<Parting> partings) =>
      partings.where((p) => p.wide > .0005).length *
      5 *
      (_over.length + _down.length) *
      2;

  static const _across = [0.0, .3, .5, .7, 1.0];
  static const _deep = [1.0, .66, .16, .6, .96];

  int _gap(
    BookSpace space,
    Parting parting,
    List<Parting> partings,
    Float32List points,
    Int32List colors,
    List<int> order,
    int start,
  ) {
    final h = look.tall / 2, d = look.deep;
    final rows = _over.length + _down.length;
    var v = start;
    for (var c = 0; c < _across.length; c++) {
      for (var row = 0; row < rows; row++) {
        final top = row < _over.length;
        final along = top ? _over[row] : _down[row - _over.length];
        final amount = top
            ? along
            : math.exp(-along * along / (2 * _reach(partings))) * .8 + .2;
        final low = _shift(parting.at - 1e-6, partings, amount);
        final high = _shift(parting.at + 1e-6, partings, amount);
        final u = parting.at + low + (high - low) * _across[c];
        space.put(
          top ? -.5 + along : .5,
          top ? -h : -h + along * 2 * h,
          d / 2 - u * d,
        );
        points[v * 2] = space.px;
        points[v * 2 + 1] = space.py;
        final light =
            _deep[c] *
            (top ? .25 + .75 * along : 1 - .5 * (1 - math.exp(-along * 12))) *
            space.pose.light;
        final color = Color.lerp(
          const Color(0xff3a2a18),
          const Color(0xfffff6e4),
          light.clamp(0, 1),
        )!;
        colors[v] = color.toARGB32();
        v++;
      }
    }
    for (var c = 0; c < _across.length - 1; c++) {
      for (var row = 0; row < rows - 1; row++) {
        final p = start + c * rows + row, q = p + rows;
        order.addAll([p, p + 1, q, q, q + 1, p + 1]);
      }
    }
    return v;
  }

  static int _packed(double r, double g, double b) =>
      0xff000000 |
      ((r * 255).round().clamp(0, 255) << 16) |
      ((g * 255).round().clamp(0, 255) << 8) |
      (b * 255).round().clamp(0, 255);

  void _firstPage(Canvas canvas, BookSpace space) {
    final h = look.tall / 2, z = look.deep / 2;
    final light = space.pose.light;
    Color shade(double by) => Color.lerp(Colors.black, paperLit, by * light)!;
    final corners = [
      space.at(-.5, -h, z),
      space.at(-.4, -h, z),
      space.at(.5, -h, z),
      space.at(-.5, h, z),
      space.at(-.4, h, z),
      space.at(.5, h, z),
    ];
    canvas.drawVertices(
      ui.Vertices(
        VertexMode.triangles,
        corners,
        colors: [
          shade(.62),
          shade(.93),
          shade(1),
          shade(.55),
          shade(.88),
          shade(.95),
        ],
        indices: const [0, 1, 3, 1, 4, 3, 1, 2, 4, 2, 5, 4],
      ),
      BlendMode.dst,
      Paint(),
    );
  }

  static const _coverX = [0.0, .018, .04, .062, .09, .3, .5, .7, .9, 1.0];
  static const _coverLight = [.82, .98, .66, .98, 1.0, 1.0, .98, .95, .92, .9];

  void _cover(Canvas canvas, BookSpace space, List<Parting> partings) {
    const over = BookLook.over;
    final h = look.tall / 2 + over;
    final swing = space.pose.hinge;
    final z0 = look.deep / 2;
    final give = -_shift(-1e-6, partings, 1) * look.deep;
    final cos = math.cos(swing), sin = math.sin(swing);
    const down = 9;
    final points = <Offset>[], textures = <Offset>[], colors = <Color>[];
    final edgeOn = space.at(-.5, -h, z0) - space.at(-.5 + cos, -h, z0 - sin);
    final side = space.at(-.5, h, z0) - space.at(-.5 + cos, h, z0 - sin);
    final up = space.at(-.5, h, z0) - space.at(-.5, -h, z0);
    final facing = -(edgeOn + side).dx * up.dy + (edgeOn + side).dy * up.dx > 0;
    if (!facing && swing > -.05) return;
    final inside = look.cloth(.3);
    for (var row = 0; row <= down; row++) {
      final v = row / down;
      for (var c = 0; c < _coverX.length; c++) {
        final x = _coverX[c] * (1 + over);
        final lift = z0 + BookLook.board + give * _coverX[c];
        points.add(space.at(-.5 + x * cos, -h + v * 2 * h, lift - x * sin));
        textures.add(
          Offset(_coverX[c] * look.cover.width, v * look.cover.height),
        );
        final light =
            _coverLight[c] *
            (1.03 - .22 * v) *
            space.pose.light *
            (facing ? 1 : .8);
        colors.add(
          facing
              ? Color.lerp(Colors.black, Colors.white, light.clamp(0, 1))!
              : Color.lerp(Colors.black, inside, light.clamp(0, 1))!,
        );
      }
    }
    final order = <int>[];
    final n = _coverX.length;
    for (var row = 0; row < down; row++) {
      for (var c = 0; c < n - 1; c++) {
        final p = row * n + c;
        order.addAll([p, p + 1, p + n, p + 1, p + n + 1, p + n]);
      }
    }
    canvas.drawVertices(
      ui.Vertices(
        VertexMode.triangles,
        points,
        textureCoordinates: facing ? textures : null,
        colors: colors,
        indices: order,
      ),
      facing ? BlendMode.modulate : BlendMode.dst,
      facing
          ? (Paint()
              ..filterQuality = FilterQuality.medium
              ..shader = ui.ImageShader(
                look.cover,
                TileMode.clamp,
                TileMode.clamp,
                Matrix4.identity().storage,
                filterQuality: FilterQuality.medium,
              ))
          : Paint(),
    );
  }

  @override
  bool shouldRepaint(BookPainter old) =>
      old.look != look || old.part != part || old.pose != pose;
}
