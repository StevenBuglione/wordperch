import 'package:material_ui/material_ui.dart';

import 'glass_pane.dart';

class GrowingGlass extends StatefulWidget {
  const GrowingGlass({
    required this.motion,
    required this.shape,
    required this.child,
    super.key,
  });
  final Listenable motion;
  final ValueGetter<RRect> shape;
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
    shapes: (_) {
      final area = widget.shape();
      return [GlassShape(area.outerRect, area.tlRadiusX)];
    },
    child: ClipRRect(
      clipper: _Shape(widget.motion, widget.shape),
      child: Listener(
        onPointerDown: (event) =>
            light.value = GlassTouch(event.localPosition, .13),
        onPointerUp: (_) => light.value = null,
        onPointerCancel: (_) => light.value = null,
        child: widget.child,
      ),
    ),
  );
}

class _Shape extends CustomClipper<RRect> {
  const _Shape(Listenable motion, this.shape) : super(reclip: motion);
  final ValueGetter<RRect> shape;

  @override
  RRect getClip(Size size) => shape();

  @override
  bool shouldReclip(_Shape old) => old.shape != shape;
}
