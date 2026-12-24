import 'package:flutter/gestures.dart';
import 'package:material_ui/material_ui.dart';

import '../domain/menu_lean.dart';
import '../domain/submenu_step.dart';
import 'glass_hold.dart';
import 'motion.dart';

class MenuGive extends GlassGive {
  MenuGive(
    TickerProvider ticker, {
    required this.menu,
    required this.held,
    required this.scrolls,
    required this.still,
    this.behind = kAlwaysDismissedAnimation,
  }) : _across = AnimationController.unbounded(vsync: ticker),
       _down = AnimationController.unbounded(vsync: ticker),
       _tall = AnimationController.unbounded(vsync: ticker) {
    GestureBinding.instance.pointerRouter.addGlobalRoute(_touched);
  }

  final RenderBox? Function() menu;
  final Offset Function() held;
  final ValueGetter<bool> scrolls, still;
  final Animation<double> behind;
  final AnimationController _across, _down, _tall;
  final _others = <int>{};
  int? _finger;

  static const slack = 4.0;
  Offset? _from;

  @override
  late final Listenable motion = Listenable.merge([
    _across,
    _down,
    _tall,
    behind,
  ]);

  @override
  bool get rests => _calm && (behind.value == 0 || still());

  bool get _calm => _across.value == 0 && _down.value == 0 && _tall.value == 0;

  @override
  Rect place(Rect rest) {
    if (rests) return rest;
    final leant = _calm
        ? rest
        : MenuLean(
            Offset(_across.value, _down.value),
            _tall.value,
          ).place(rest, held());
    return still() ? leant : SubmenuStep.back(leant, behind.value, held());
  }

  void _touched(PointerEvent event) {
    switch (event) {
      case PointerDownEvent():
        final box = menu();
        final inside =
            box != null &&
            (Offset.zero & box.size).contains(
              box.globalToLocal(event.position),
            );
        if (_finger == null && inside) {
          _finger = event.pointer;
          _from = event.position;
        } else {
          _others.add(event.pointer);
        }
      case PointerMoveEvent():
        if (_others.contains(event.pointer) || still() || behind.value > 0) {
          return;
        }
        _finger ??= event.pointer;
        if (_finger == event.pointer) _follow(event.position);
      case PointerUpEvent() || PointerCancelEvent():
        _others.remove(event.pointer);
        if (_finger != event.pointer) return;
        _finger = _from = null;
        _lean(MenuLean.none, UiSpring.sway);
    }
  }

  void _follow(Offset finger) {
    final box = menu();
    if (box == null) return;
    final rest = Offset.zero & box.size, at = box.globalToLocal(finger);
    if (scrolls() && rest.contains(at)) return;
    if (_from case final from? when (finger - from).distance < slack) return;
    _from = null;
    _lean(MenuLean.towards(at, rest), UiSpring.touch);
  }

  void _lean(MenuLean to, SpringDescription feel) {
    _across.spring(to.drift.dx, feel, still: still());
    _down.spring(to.drift.dy, feel, still: still());
    _tall.spring(to.tall, feel, still: still());
  }

  void dispose() {
    GestureBinding.instance.pointerRouter.removeGlobalRoute(_touched);
    _across.dispose();
    _down.dispose();
    _tall.dispose();
  }
}
