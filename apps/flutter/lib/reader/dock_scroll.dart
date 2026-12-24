import 'package:flutter/gestures.dart';
import 'package:flutter/widgets.dart';

import '../ui/adaptive.dart';

class DockScroll extends StatefulWidget {
  const DockScroll({required this.child, super.key});
  final Widget child;

  static DockScrollState of(BuildContext context) =>
      context.findAncestorStateOfType<DockScrollState>()!;

  static DockScrollState? maybeOf(BuildContext context) =>
      context.findAncestorStateOfType<DockScrollState>();

  static Widget content(Widget child) =>
      Builder(builder: (context) => of(context).observe(context, child));

  @override
  State<DockScroll> createState() => DockScrollState();
}

class DockScrollState extends State<DockScroll> {
  final compact = ValueNotifier(false);
  final squeeze = ValueNotifier<double>(0);
  static const run = 60.0;
  static const collapseDistance = kTouchSlop + run;
  static const expandDistance = 16.0;
  final pointers = <int>{};
  Offset? start;
  bool vertical = false;
  double wheelTravel = 0, spared = 0;
  bool Function() whole = () => false;

  bool get folded => compact.value && !whole();

  @override
  void dispose() {
    compact.dispose();
    squeeze.dispose();
    super.dispose();
  }

  void reset() {
    start = null;
    wheelTravel = 0;
    squeeze.value = 0;
    compact.value = false;
  }

  void down(PointerDownEvent event) {
    pointers.add(event.pointer);
    wheelTravel = spared = 0;
    vertical = false;
    start = pointers.length == 1 && event.kind != PointerDeviceKind.mouse
        ? event.position
        : null;
  }

  void finish(PointerEvent event) {
    pointers.remove(event.pointer);
    start = null;
    squeeze.value = 0;
  }

  bool move(double dy) {
    if (!compact.value && dy >= collapseDistance) {
      compact.value = true;
      return true;
    }
    if (compact.value && dy <= -expandDistance) {
      compact.value = false;
      return true;
    }
    return false;
  }

  void drag(PointerMoveEvent event) {
    final origin = start;
    if (origin == null || !pointers.contains(event.pointer)) return;
    final delta = event.position - origin;
    if (!vertical) {
      if (delta.distanceSquared < kTouchSlop * kTouchSlop) return;
      if (delta.dx.abs() >= delta.dy.abs()) {
        start = null;
        return;
      }
      vertical = true;
    }
    final continuing = compact.value ? delta.dy < 0 : delta.dy > 0;
    if (continuing || move(-delta.dy)) {
      start = event.position;
      squeeze.value = spared = 0;
    } else if (!compact.value) {
      final pulled = ((-delta.dy - kTouchSlop) / run).clamp(0.0, 1.0);
      if (whole()) spared = pulled;
      squeeze.value = spared < 1 && pulled > spared
          ? (pulled - spared) / (1 - spared)
          : 0;
    }
  }

  void wheel(PointerSignalEvent event) {
    if (event is! PointerScrollEvent || pointers.isNotEmpty) return;
    scrollBy(event.scrollDelta);
  }

  void scrollBy(Offset delta) {
    if (delta.dy.abs() <= delta.dx.abs()) return;
    if (wheelTravel.sign != delta.dy.sign) wheelTravel = 0;
    wheelTravel += delta.dy;
    if (move(wheelTravel)) wheelTravel = 0;
  }

  Widget observe(BuildContext context, Widget child) {
    final enabled =
        displayOf(context).mobile &&
        !MediaQuery.accessibleNavigationOf(context) &&
        MediaQuery.viewInsetsOf(context).bottom == 0;
    return Listener(
      behavior: HitTestBehavior.translucent,
      onPointerDown: enabled ? down : null,
      onPointerMove: enabled ? drag : null,
      onPointerSignal: enabled ? wheel : null,
      onPointerPanZoomStart: enabled ? (_) => wheelTravel = 0 : null,
      onPointerPanZoomUpdate: enabled
          ? (e) {
              if (e.scale == 1 && e.rotation == 0) scrollBy(-e.panDelta);
            }
          : null,
      onPointerUp: finish,
      onPointerCancel: finish,
      child: child,
    );
  }

  @override
  Widget build(BuildContext context) => widget.child;
}
