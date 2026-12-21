import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

import 'glass_flight.dart';

class PhoneGlass extends StatefulWidget {
  const PhoneGlass({
    required this.radius,
    required this.overArtwork,
    required this.dock,
    this.captioned = false,
    required this.child,
    super.key,
  });

  final double radius;
  final bool overArtwork, dock, captioned;
  final Widget child;

  @override
  State<PhoneGlass> createState() => _PhoneGlassState();
}

class _PhoneGlassState extends State<PhoneGlass> {
  final _light = ValueNotifier<Offset?>(null);
  int? _pointer;

  void _end(PointerEvent e) {
    if (_pointer != e.pointer) return;
    _pointer = null;
    _light.value = null;
  }

  @override
  void dispose() {
    _pointer = null;
    _light.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final radius = widget.radius;
    final capsule = radius >= 40;
    final moving = GlassFlight.of(context);
    final corners = BorderRadius.circular(radius);
    final reduced = MediaQuery.disableAnimationsOf(context);
    return DecoratedBox(
      decoration: BoxDecoration(
        borderRadius: corners,
        boxShadow: const [
          BoxShadow(
            color: Color(0x26000000),
            blurRadius: 17,
            offset: Offset(0, 5),
          ),
          BoxShadow(
            color: Color(0x15000000),
            blurRadius: 3,
            offset: Offset(0, 1),
          ),
        ],
      ),
      child: ClipRRect(
        borderRadius: corners,
        child: BackdropFilter(
          enabled: !moving,
          filter: widget.captioned
              ? _captioned
              : widget.dock
              ? _dock
              : widget.overArtwork
              ? _art
              : capsule
              ? _control
              : _menu,
          child: ColoredBox(
            color: !moving
                ? Colors.transparent
                : widget.overArtwork
                ? const Color(0x99424244)
                : const Color(0xb83a3a3c),
            child: Listener(
              behavior: HitTestBehavior.translucent,
              onPointerDown: (e) {
                if (!mounted || _pointer != null) return;
                _pointer = e.pointer;
                _light.value = e.localPosition;
              },
              onPointerMove: (e) {
                if (_pointer == e.pointer && !reduced) {
                  _light.value = e.localPosition;
                }
              },
              onPointerUp: _end,
              onPointerCancel: _end,
              child: CustomPaint(
                painter: _TouchLight(_light),
                foregroundPainter: _Rim(radius, _light, widget.dock),
                child: widget.child,
              ),
            ),
          ),
        ),
      ),
    );
  }
}

ui.ImageFilter _material(
  double sigma,
  double light,
  double color,
  double floor, {
  double opacity = 1,
}) {
  final mix = light - color;
  final r = .213 * mix, g = .715 * mix, b = .072 * mix;
  return ui.ImageFilter.compose(
    inner: ui.ImageFilter.blur(
      sigmaX: sigma,
      sigmaY: sigma,
      tileMode: TileMode.clamp,
    ),
    outer: ColorFilter.matrix([
      color + r,
      g,
      b,
      0,
      floor,
      r,
      color + g,
      b,
      0,
      floor,
      r,
      g,
      color + b,
      0,
      floor + 2,
      0,
      0,
      0,
      opacity,
      0,
    ]),
  );
}

final _captioned = _material(5.4, .30, .56, 36, opacity: .95);
final _dock = _material(3.3, .23, .46, 37, opacity: .82);
final _art = _material(11, .37, .70, 23);
final _control = _material(14, .34, .46, 26);
final _menu = _material(22, .26, .35, 33);

class _TouchLight extends CustomPainter {
  _TouchLight(this.point) : super(repaint: point);
  final ValueNotifier<Offset?> point;

  @override
  void paint(Canvas canvas, Size size) {
    final p = point.value;
    if (p == null) return;
    final area = Offset.zero & size;
    canvas.drawRect(
      area,
      Paint()
        ..shader = ui.Gradient.radial(p, 82, const [
          Color(0x22ffffff),
          Color(0x00ffffff),
        ]),
    );
  }

  @override
  bool shouldRepaint(_TouchLight old) => old.point != point;
}

class _Rim extends CustomPainter {
  static const _dockRim = LinearGradient(
    begin: Alignment.topCenter,
    end: Alignment.bottomCenter,
    colors: [
      Color(0x61ffffff),
      Color(0x20ffffff),
      Color(0x0cffffff),
      Color(0x29ffffff),
      Color(0x50ffffff),
    ],
    stops: [0, .12, .48, .93, 1],
  );
  static const _controlRim = LinearGradient(
    begin: Alignment.topLeft,
    end: Alignment.bottomRight,
    colors: [
      Color(0x9cffffff),
      Color(0x34ffffff),
      Color(0x13ffffff),
      Color(0x30ffffff),
      Color(0x79ffffff),
    ],
    stops: [0, .15, .52, .84, 1],
  );

  _Rim(this.radius, this.point, this.dock) : super(repaint: point);
  final double radius;
  final bool dock;
  final ValueNotifier<Offset?> point;

  @override
  void paint(Canvas canvas, Size size) {
    if (size.shortestSide < 2) return;
    final area = Offset.zero & size;
    final rim = RRect.fromRectAndRadius(
      area.deflate(.45),
      Radius.circular(radius),
    );
    final edge = Paint()
      ..style = PaintingStyle.stroke
      ..strokeWidth = .9;
    edge.shader = (dock ? _dockRim : _controlRim).createShader(area);
    if (size.shortestSide >= 12) {
      final depth = const LinearGradient(
        begin: Alignment.topCenter,
        end: Alignment.bottomCenter,
        colors: [
          Color(0x16ffffff),
          Color(0x00ffffff),
          Color(0x00000000),
          Color(0x1c000000),
          Color(0x0effffff),
        ],
        stops: [0, .1, .74, .95, 1],
      ).createShader(area);
      canvas.drawRRect(
        rim.deflate(1.3),
        Paint()
          ..style = PaintingStyle.stroke
          ..strokeWidth = 1.8
          ..shader = depth,
      );
    }
    canvas.drawRRect(rim, edge);
    final p = point.value;
    if (p != null) {
      edge.shader = ui.Gradient.radial(p, 88, const [
        Color(0xcaffffff),
        Color(0x00ffffff),
      ]);
      canvas.drawRRect(rim, edge);
    }
  }

  @override
  bool shouldRepaint(_Rim old) =>
      radius != old.radius || point != old.point || dock != old.dock;
}
