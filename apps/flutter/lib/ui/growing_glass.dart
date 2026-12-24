import 'package:material_ui/material_ui.dart';

import 'glass_pane.dart';
import 'ground_sheet.dart' show Groundless;

class GrowingGlass extends StatefulWidget {
  GrowingGlass({
    required this.motion,
    required ValueGetter<RRect> shape,
    required this.child,
    this.presence,
    super.key,
  }) : shape = ((_) => shape()),
       tip = null,
       melt = null,
       frost = null,
       clips = true;
  const GrowingGlass.within({
    required this.motion,
    required this.shape,
    required this.child,
    this.presence,
    super.key,
  }) : tip = null,
       melt = null,
       frost = null,
       clips = true;
  const GrowingGlass.clipped({
    required this.motion,
    required this.shape,
    required this.child,
    this.presence,
    super.key,
  }) : tip = null,
       melt = null,
       frost = null,
       clips = true;
  const GrowingGlass.sized({
    required this.motion,
    required this.shape,
    required this.child,
    required this.tip,
    required this.melt,
    required this.frost,
    this.presence,
    super.key,
  }) : clips = false;
  final Listenable motion;
  final RRect Function(Size size) shape;
  final RRect? Function(Size size)? tip;
  final ValueGetter<double>? presence, melt;
  final double Function(Size size)? frost;
  final bool clips;
  final Widget child;

  @override
  State<GrowingGlass> createState() => _GrowingGlassState();
}

class _GrowingGlassState extends State<GrowingGlass> {
  final light = ValueNotifier<GlassTouch?>(null);

  @override
  void dispose() {
    light.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final inside = Listener(
      onPointerDown: (event) =>
          light.value = GlassTouch(event.localPosition, .13),
      onPointerUp: (_) => light.value = null,
      onPointerCancel: (_) => light.value = null,
      child: Groundless(child: widget.child),
    );
    return GlassPane(
      motion: widget.motion,
      touch: light,
      presence: widget.presence,
      melt: widget.melt,
      shapes: (size) => [
        for (final area in [widget.shape(size), widget.tip?.call(size)])
          if (area != null)
            GlassShape(
              area.outerRect,
              area.tlRadiusX,
              frost: widget.frost?.call(size) ?? 1,
            ),
      ],
      child: widget.clips
          ? ClipRSuperellipse(
              clipper: _Shape(widget.motion, widget.shape),
              child: inside,
            )
          : inside,
    );
  }
}

class _Shape extends CustomClipper<RSuperellipse> {
  const _Shape(Listenable motion, this.shape) : super(reclip: motion);
  final RRect Function(Size size) shape;

  @override
  RSuperellipse getClip(Size size) {
    final area = shape(size);
    return RSuperellipse.fromRectAndRadius(area.outerRect, area.tlRadius);
  }

  @override
  bool shouldReclip(_Shape old) => old.shape != shape;
}
