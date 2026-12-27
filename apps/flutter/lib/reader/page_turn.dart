import 'package:flutter/gestures.dart'
    show DragStartBehavior, kTouchSlop, PointerDeviceKind;
import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import '../ui/hand_speed.dart';

class PageFade extends StatelessWidget {
  const PageFade({required this.start, required this.child, super.key});
  final int start;
  final Widget child;

  static Widget _layers(Widget? current, List<Widget> previous) => Stack(
    alignment: Alignment.topLeft,
    children: [
      if (previous.isNotEmpty)
        Positioned.fill(
          child: ExcludeFocus(
            child: ExcludeSemantics(child: IgnorePointer(child: previous.last)),
          ),
        ),
      ?current,
    ],
  );

  @override
  Widget build(BuildContext context) {
    final duration = motion(context, UiMotion.pageTurn);
    if (duration == Duration.zero) return child;
    return AnimatedSwitcher(
      duration: duration,
      switchInCurve: Curves.easeInOut,
      switchOutCurve: Curves.easeInOut,
      layoutBuilder: _layers,
      child: KeyedSubtree(key: ValueKey(start), child: child),
    );
  }
}

class PageSwipe extends StatefulWidget {
  const PageSwipe({required this.width, required this.turn, super.key});
  final double width;
  final ValueChanged<bool> turn;

  @override
  State<PageSwipe> createState() => _PageSwipeState();
}

class _PageSwipeState extends State<PageSwipe> {
  Offset? _origin;
  Offset _delta = Offset.zero;

  void _cancel() => _origin = null;

  void _update(DragUpdateDetails details) {
    final start = _origin;
    if (start == null) return;
    _delta = details.localPosition - start;
    if (_delta.dy.abs() > _delta.dx.abs() && _delta.dy.abs() > kTouchSlop) {
      _cancel();
    }
  }

  void _release(DragEndDetails details) {
    if (_origin == null) return;
    _cancel();
    final dx = _delta.dx;
    if (dx.abs() < _delta.dy.abs() * 1.4) return;
    final speed = details.primaryVelocity ?? 0;
    final flick = speed.abs() > 100;
    if (flick && speed.sign != dx.sign) return;
    final threshold = flick
        ? kTouchSlop
        : (widget.width * .18).clamp(48.0, 112.0);
    if (dx.abs() >= threshold) widget.turn(dx < 0);
  }

  @override
  Widget build(BuildContext context) => Listener(
    onPointerCancel: (_) => _cancel(),
    behavior: HitTestBehavior.translucent,
    child: HandDetector(
      excludeFromSemantics: true,
      supportedDevices: const {PointerDeviceKind.touch},
      behavior: HitTestBehavior.translucent,
      dragStartBehavior: DragStartBehavior.down,
      onHorizontalDragDown: (details) {
        _origin = details.localPosition;
        _delta = Offset.zero;
      },
      onHorizontalDragUpdate: _update,
      onHorizontalDragCancel: _cancel,
      onHorizontalDragEnd: _release,
    ),
  );
}
