import 'package:material_ui/material_ui.dart';

import 'glass_pane.dart';
import 'ground_sheet.dart' show Groundless;

class GrowingGlass extends StatefulWidget {
  GrowingGlass({
    required this.motion,
    required ValueGetter<RRect> shape,
    required this.child,
    super.key,
  }) : shape = ((_) => shape()),
       presence = null;
  const GrowingGlass.sized({
    required this.motion,
    required this.shape,
    required this.child,
    this.presence,
    super.key,
  });
  final Listenable motion;
  final RRect Function(Size size) shape;
  final ValueGetter<double>? presence;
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
  Widget build(BuildContext context) => GlassPane(
    motion: widget.motion,
    touch: light,
    presence: widget.presence,
    shapes: (size) {
      final area = widget.shape(size);
      return [GlassShape(area.outerRect, area.tlRadiusX)];
    },
    child: ClipRSuperellipse(
      clipper: _Shape(widget.motion, widget.shape),
      child: Listener(
        onPointerDown: (event) =>
            light.value = GlassTouch(event.localPosition, .13),
        onPointerUp: (_) => light.value = null,
        onPointerCancel: (_) => light.value = null,
        child: Groundless(child: widget.child),
      ),
    ),
  );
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
