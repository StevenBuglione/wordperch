import 'dart:async';

import 'package:flutter/gestures.dart';
import 'package:material_ui/material_ui.dart';

import 'hand_speed.dart';
import 'motion.dart';

class SheetPull extends StatefulWidget {
  const SheetPull({required this.child, super.key});
  final Widget child;

  static bool away(BuildContext context) =>
      context.findAncestorStateOfType<_SheetPullState>()?._closing ?? false;

  static double enough(double height) => (height * .17).clamp(72.0, 156.0);

  @override
  State<SheetPull> createState() => _SheetPullState();
}

class _SheetPullState extends State<SheetPull>
    with SingleTickerProviderStateMixin {
  late final _drop = AnimationController.unbounded(vsync: this, value: 0);
  ScrollBehavior? _behavior;
  VelocityTracker? _speed;
  int? _finger;
  bool _fromTop = false, _closing = false;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final around = ScrollConfiguration.of(context);
    _behavior = around.copyWith(
      physics: _PullPhysics(this, parent: around.getScrollPhysics(context)),
    );
  }

  @override
  void dispose() {
    _drop.dispose();
    super.dispose();
  }

  double take(double by) {
    if (!_fromTop || _closing) return 0;
    final next = _drop.value + by;
    final kept = next < 0 ? 0.0 : next;
    final taken = kept - _drop.value;
    if (taken != 0) _drop.value = kept;
    return taken;
  }

  static bool _atTop(ScrollMetrics list) =>
      list.axisDirection == AxisDirection.down && list.extentBefore < .5;

  bool _started(ScrollStartNotification start) {
    if (start.dragDetails != null && start.metrics.axis == Axis.vertical) {
      _drop.stop();
      _fromTop = _atTop(start.metrics);
    }
    return false;
  }

  void _down(PointerDownEvent e) {
    if (_finger != null) return;
    _finger = e.pointer;
    _speed = HandSpeed.withKind(e.kind)..addPosition(e.timeStamp, e.position);
    _fromTop = false;
  }

  void _move(PointerMoveEvent e) {
    if (e.pointer == _finger) _speed?.addPosition(e.timeStamp, e.position);
  }

  void _up(PointerUpEvent e) {
    if (e.pointer != _finger) return;
    final pulled = _drop.value;
    final fast = _speed?.getVelocity().pixelsPerSecond.dy ?? 0;
    final enough = SheetPull.enough(
      context.size?.height ?? MediaQuery.sizeOf(context).height,
    );
    _let();
    pulled > enough || pulled > 24 && fast > 700 ? _close() : _settle();
  }

  void _let() {
    _finger = _speed = null;
    _fromTop = false;
  }

  void _cancel(PointerCancelEvent e) {
    if (e.pointer != _finger) return;
    _let();
    _settle();
  }

  void _settle() {
    if (_drop.value == 0) return;
    unawaited(
      _drop.animateTo(
        0,
        duration: motion(context, 245),
        curve: Curves.easeOutCubic,
      ),
    );
  }

  bool _sunk(DraggableScrollableNotification sheet) {
    if (sheet.extent != sheet.minExtent || !sheet.shouldCloseOnMinExtent) {
      return false;
    }
    if (_closing) return true;
    final kept = ModalRoute.of(context)?.popDisposition;
    if (kept != RoutePopDisposition.doNotPop) return false;
    _close();
    return true;
  }

  void _close() {
    final route = ModalRoute.of(context);
    if (route is! ModalBottomSheetRoute) return _settle();
    _closing = true;
    WidgetsBinding.instance.addPostFrameCallback((_) async {
      if (mounted &&
          route.isCurrent &&
          route.animation?.status != AnimationStatus.reverse) {
        await route.navigator?.maybePop();
      }
      _closing = false;
      if (mounted && route.isActive) _settle();
    });
    WidgetsBinding.instance.scheduleFrame();
  }

  @override
  Widget build(BuildContext context) => Listener(
    behavior: HitTestBehavior.translucent,
    onPointerDown: _down,
    onPointerMove: _move,
    onPointerCancel: _cancel,
    onPointerUp: _up,
    child: AnimatedBuilder(
      animation: _drop,
      builder: (_, child) =>
          Transform.translate(offset: Offset(0, _drop.value), child: child),
      child: GestureDetector(
        excludeFromSemantics: true,
        onVerticalDragStart: (_) {
          _drop.stop();
          _fromTop = true;
        },
        onVerticalDragUpdate: (drag) => take(drag.delta.dy),
        child: NotificationListener<ScrollStartNotification>(
          onNotification: _started,
          child: NotificationListener<DraggableScrollableNotification>(
            onNotification: _sunk,
            child: ScrollConfiguration(
              behavior: _behavior!,
              child: widget.child,
            ),
          ),
        ),
      ),
    ),
  );
}

class _PullPhysics extends ScrollPhysics {
  const _PullPhysics(this.sheet, {super.parent});
  final _SheetPullState sheet;

  @override
  _PullPhysics applyTo(ScrollPhysics? ancestor) =>
      _PullPhysics(sheet, parent: buildParent(ancestor));

  @override
  double applyPhysicsToUserOffset(ScrollMetrics position, double offset) {
    final taken = offset < 0 || _SheetPullState._atTop(position)
        ? sheet.take(offset)
        : 0.0;
    final left = offset - taken;
    return left == 0 ? 0 : super.applyPhysicsToUserOffset(position, left);
  }
}
