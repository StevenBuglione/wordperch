import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

import '../cards/models.dart';
import 'figure.dart';
import 'indoors.dart';
import 'light.dart';
import 'outdoors.dart';
import 'shape.dart';
import 'spec.dart';
import 'things.dart';
import 'weather.dart';

double _ease(double t) => Curves.easeInOutCubic.transform(t.clamp(0, 1));

class ScenePainter extends CustomPainter {
  ScenePainter(this.spec, this.step, this.turn);
  final SceneSpec spec;
  final double step, turn;

  @override
  bool shouldRepaint(ScenePainter old) =>
      old.step != step || old.turn != turn || !identical(old.spec, spec);

  double here(Actor a) =>
      _ease(step - a.enters + 1) * (1 - _ease(step - a.leaves + 1));

  Fields? beat(int n) => spec.beats.elementAtOrNull(n);

  @override
  void paint(Canvas canvas, Size size) {
    if (size.isEmpty) return;
    final light = SceneLight(spec);
    final back = Backdrop(canvas, size, spec, light, turn);
    canvas
      ..save()
      ..clipRect(Offset.zero & size);
    _camera(canvas, size, back);
    spec.place.inside ? back.indoors() : back.outdoors();
    final all = <Actor>[...spec.things, ...spec.people]
      ..sort((a, b) => _depth(a).compareTo(_depth(b)));
    for (final a in all.where((a) => a.far)) {
      _actor(canvas, back, a);
    }
    weather(canvas, size, spec, light, turn, behind: true);
    for (final a in all.where((a) => !a.far)) {
      _actor(canvas, back, a);
    }
    canvas.restore();
    weather(canvas, size, spec, light, turn, behind: false);
    _grade(canvas, size, light);
  }

  int _depth(Actor a) {
    final flat = a is Thing && (looks[a.kind]?.hangs ?? 0) > 0;
    final set = a is Thing && a.on.isNotEmpty;
    return (a.far
            ? 0
            : a.near
            ? 40
            : 20) +
        (flat
            ? -5
            : set
            ? 3
            : a is Figure
            ? 2
            : 0);
  }

  void _camera(Canvas canvas, Size size, Backdrop back) {
    (double, Offset) view(int n) {
      final zoom = spec.close ? 1.35 : 1.0;
      final target = spec.named(beat(n)?.text('focus') ?? '');
      if (target == null) {
        return (zoom, Offset(size.width / 2, back.floor - back.unit * .3));
      }
      return (
        zoom + .32,
        Offset(
          size.width * target.to / 100,
          _base(back, target) - _tall(back, target) * .72,
        ),
      );
    }

    final low = view(step.floor()), high = view(step.ceil());
    final t = _ease(step - step.floorToDouble());
    final zoom = ui.lerpDouble(low.$1, high.$1, t)! + .012 * back.swing(1);
    final at = Offset.lerp(low.$2, high.$2, t)!;
    if (zoom < 1.02 && !spec.close) return;
    final want = Offset(size.width / 2, back.floor - back.unit * .36);
    var move = want - at * zoom;
    move = Offset(
      move.dx.clamp(size.width * (1 - zoom), 0),
      move.dy.clamp(size.height * (1 - zoom), 0),
    );
    canvas
      ..translate(move.dx, move.dy)
      ..scale(zoom);
  }

  double _person(Backdrop b) => b.unit * .88;

  double _scale(Actor a) =>
      a.size *
      (a.far
          ? .56
          : a.near
          ? 1.3
          : 1);

  double _tall(Backdrop b, Actor a) => math.min(
    _person(b) * _scale(a) * (a is Thing ? (looks[a.kind]?.tall ?? a.tall) : 1),
    math.min(
      b.floor * (a.far ? .56 : .84),
      a is Thing
          ? b.w * (a.far ? .5 : .82) * 100 / math.max(1, _wide(a))
          : double.infinity,
    ),
  );

  double _wide(Thing a) => a.parts.isEmpty
      ? lookBounds(looks[a.kind] ?? looks['letter']!).width
      : 100;

  Thing? _under(Actor a) {
    for (final t in spec.things) {
      if (t == a) continue;
      if (a.on.isNotEmpty && t.id == a.on) return t;
      if (a is Figure &&
          a.on.isEmpty &&
          t.kind == 'horse' &&
          t.far == a.far &&
          (t.at - a.at).abs() < 3) {
        return t;
      }
    }
    return null;
  }

  double _base(Backdrop b, Actor a) {
    final under = _under(a);
    if (under != null && a is Figure) {
      final seat = switch (under.kind) {
        'horse' => .64,
        'chair' || 'armchair' || 'bed' || 'crate' || 'barrel' => .0,
        _ => .5,
      };
      return seat == 0
          ? _base(b, under)
          : _base(b, under) -
                _tall(b, under) * seat +
                _person(b) * _scale(a) * .3;
    }
    if (under != null) return _base(b, under) - _tall(b, under) * .97;
    final line = a.far
        ? b.floor + b.unit * .01
        : a.near
        ? b.floor + b.unit * .34
        : b.floor + b.unit * (a is Figure ? .15 : .1);
    final hangs = a is Thing ? looks[a.kind]?.hangs ?? 0 : 0;
    return (hangs > 0 ? b.floor - _person(b) * hangs * .62 : line) -
        a.up / 100 * _person(b);
  }

  void _actor(Canvas canvas, Backdrop b, Actor a) {
    final shown = here(a);
    if (shown <= 0) return;
    final under = _under(a);
    final rests = under != null && !a.placed;
    final from = rests ? under.at : a.at;
    final to = rests ? under.to : a.to;
    var x = ui.lerpDouble(from, to, _ease(step - a.moves + 1))! / 100;
    if (under != null && a is Thing) {
      final top = lookBounds(looks[under.kind] ?? looks['table']!);
      final half =
          math.max(
            0,
            top.width * .42 * _tall(b, under) / 100 -
                lookBounds(looks[a.kind] ?? looks['cup']!).width *
                    .5 *
                    _tall(b, a) /
                    100,
          ) /
          b.w;
      x = x.clamp(under.at / 100 - half, under.at / 100 + half);
    }
    final base = _base(b, a);
    final scale = (a is Figure ? _person(b) * _scale(a) : _tall(b, a)) / 100;
    final wide = 190 * scale, high = 135 * scale;
    final at = Offset(b.w * x, base + (1 - shown) * b.unit * .05);
    final floats = a is Thing && ((looks[a.kind]?.hangs ?? 0) > 0 || a.up > 0);
    if (!floats && under == null) {
      canvas.drawOval(
        Rect.fromCenter(
          center: Offset(at.dx, base),
          width: (a is Figure ? 34 : 60) * scale,
          height: 7 * scale,
        ),
        Paint()
          ..color = Colors.black.withValues(alpha: .34 * shown)
          ..maskFilter = MaskFilter.blur(BlurStyle.normal, 3 + 2 * scale),
      );
    }
    if (a is Thing) _glow(canvas, b, a, at, scale, shown);
    final area = Rect.fromLTRB(
      at.dx - wide,
      at.dy - high,
      at.dx + wide,
      at.dy + 14 * scale,
    );
    canvas
      ..saveLayer(area, Paint()..color = Colors.white.withValues(alpha: shown))
      ..save()
      ..translate(at.dx, at.dy)
      ..scale(a.left ? -scale : scale, scale);
    if (a is Figure) {
      final hand = FigurePen(
        canvas,
        a,
        turn,
        riding: under?.kind == 'horse',
      ).draw();
      if (looks[a.holds] case final look?) {
        canvas
          ..save()
          ..translate(hand.dx + 2, hand.dy + 4)
          ..scale(math.max(.14, look.tall * .72));
        paintParts(canvas, look.parts, Color(look.color), b.light);
        canvas.restore();
      }
    } else if (a is Thing) {
      _thing(canvas, b, a);
    }
    canvas.restore();
    final lit = b.spec.hour == Hour.night ? .26 : .34;
    canvas
      ..drawRect(
        area,
        Paint()
          ..blendMode = BlendMode.srcATop
          ..shader = ui.Gradient.linear(
            Offset(at.dx + 26 * scale, at.dy - 100 * scale),
            Offset(at.dx - 26 * scale, at.dy),
            [
              b.light.glow.withValues(alpha: lit),
              b.light.glow.withValues(alpha: 0),
              Color.lerp(
                b.light.top,
                Colors.black,
                .6,
              )!.withValues(alpha: .22 + b.light.dark * .55),
            ],
            const [0, .4, 1],
          ),
      )
      ..drawRect(
        area,
        Paint()
          ..blendMode = BlendMode.srcATop
          ..color = b.light.low.withValues(alpha: a.far ? .38 : .05),
      )
      ..restore();
  }

  void _glow(
    Canvas canvas,
    Backdrop b,
    Thing a,
    Offset at,
    double scale,
    double shown,
  ) {
    final much = looks[a.kind]?.glow ?? 0;
    if (much <= 0) return;
    final center = at - Offset(0, 62 * scale);
    final reach = b.unit * .5 * much * (1 + .04 * b.swing(40, a.at / 100));
    canvas.drawCircle(
      center,
      reach,
      Paint()
        ..blendMode = BlendMode.plus
        ..shader = ui.Gradient.radial(center, reach, [
          const Color(
            0xffffb35c,
          ).withValues(alpha: shown * (.16 + b.light.dark * .55)),
          const Color(0x00ffb35c),
        ]),
    );
  }

  void _thing(Canvas canvas, Backdrop b, Thing a) {
    final look = looks[a.kind];
    final parts = look?.parts ?? a.parts;
    if (look == null && parts.isEmpty) return;
    paintParts(
      canvas,
      parts,
      a.color ?? Color(look?.color ?? 0xffb98f6c),
      b.light,
      pane: (path) => _inside(canvas, b, a, path),
    );
  }

  void _inside(Canvas canvas, Backdrop b, Thing a, Path path) {
    final box = path.getBounds();
    canvas
      ..save()
      ..clipPath(path)
      ..drawRect(
        box,
        Paint()
          ..shader = ui.Gradient.linear(
            box.topLeft,
            box.bottomRight,
            a.kind == 'mirror'
                ? [
                    Color.lerp(b.light.low, Colors.white, .5)!,
                    Color.lerp(b.light.low, const Color(0xff556070), .5)!,
                  ]
                : [b.light.top, b.light.low],
          ),
      );
    final seen = spec.people.where((p) => p.id == a.shows).firstOrNull;
    if (seen != null && here(seen) > 0) {
      canvas
        ..save()
        ..translate(box.center.dx, box.bottom + 58)
        ..scale(a.left ? 1.18 : -1.18, 1.18);
      FigurePen(canvas, seen, turn).draw();
      canvas.restore();
    } else if (a.kind != 'mirror') {
      canvas.drawPath(
        Path()
          ..moveTo(box.left, box.bottom)
          ..lineTo(box.left, box.bottom - box.height * .3)
          ..quadraticBezierTo(
            box.left + box.width * .3,
            box.bottom - box.height * .55,
            box.left + box.width * .56,
            box.bottom - box.height * .26,
          )
          ..quadraticBezierTo(
            box.left + box.width * .8,
            box.bottom - box.height * .46,
            box.right,
            box.bottom - box.height * .2,
          )
          ..lineTo(box.right, box.bottom)
          ..close(),
        Paint()..color = b.light.dim(b.light.ground),
      );
    }
    canvas
      ..drawPath(
        Path()
          ..moveTo(box.left + box.width * .1, box.bottom)
          ..lineTo(box.left + box.width * .5, box.top)
          ..lineTo(box.left + box.width * .66, box.top)
          ..lineTo(box.left + box.width * .26, box.bottom)
          ..close(),
        Paint()..color = const Color(0x24ffffff),
      )
      ..restore();
  }

  void _grade(Canvas canvas, Size size, SceneLight light) {
    final at = Offset(size.width * .56, size.height * .5);
    canvas.drawRect(
      Offset.zero & size,
      Paint()
        ..shader = ui.Gradient.radial(
          at,
          size.longestSide * .72,
          [
            const Color(0x00000000),
            const Color(0x00000000),
            Colors.black.withValues(alpha: .22 + light.dark * .4),
          ],
          const [0, .5, 1],
        ),
    );
  }
}

void paintParts(
  Canvas canvas,
  List<(String, String)> parts,
  Color main,
  SceneLight? light, {
  void Function(Path path)? pane,
}) {
  for (final (tone, d) in parts) {
    final path = shape(d);
    if (tone == 'y' && pane != null) {
      pane(path);
      continue;
    }
    final color = switch (tone) {
      'b' => shade(main, -.26),
      'c' => shade(main, .22),
      'w' => const Color(0xffefe6d6),
      'k' => const Color(0xff231d24),
      'g' => const Color(0xffd6a94f),
      's' => const Color(0xffaab3bc),
      'r' => const Color(0xffb0443f),
      'n' => const Color(0xff7a5238),
      'm' => const Color(0xff4f3427),
      'l' => const Color(0xffffd18a),
      'f' => const Color(0xff6f9457),
      'e' => const Color(0xff476b48),
      't' || 'y' => const Color(0xff8fb6c4),
      _ => main,
    };
    if (tone == 'l') {
      canvas.drawPath(
        path,
        Paint()
          ..color = const Color(0x88ffb45e)
          ..maskFilter = const MaskFilter.blur(BlurStyle.normal, 7),
      );
    }
    canvas.drawPath(path, Paint()..color = color);
  }
}

Rect lookBounds(Look look) => look.parts
    .map((p) => shape(p.$2).getBounds())
    .reduce((a, b) => a.expandToInclude(b));
