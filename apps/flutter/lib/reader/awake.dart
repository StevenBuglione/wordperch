import 'dart:async';

import 'package:flutter/gestures.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

import '../data/device_screen.dart';
import '../domain/screen_rest.dart';
import '../ui/adaptive.dart';

class ScreenAwake with WidgetsBindingObserver {
  ScreenAwake(this.screen) {
    WidgetsBinding.instance.addObserver(this);
    GestureBinding.instance.pointerRouter.addGlobalRoute(_pointed);
    final state = WidgetsBinding.instance.lifecycleState;
    _front = state == null || state == AppLifecycleState.resumed;
    unawaited(screen.stayOn(on: false));
  }
  final DeviceScreen screen;
  final _needs = <Object, ScreenNeed>{};
  Timer? _rest;
  bool _front = true, _on = false;

  void need(Object by, ScreenNeed? need) {
    final before = _needs[by];
    if (need == before) return;
    if (need == null) {
      _needs.remove(by);
    } else {
      _needs[by] = need;
      _rested();
    }
    _settle();
  }

  void touched() {
    if (_needs.isEmpty || !_front) return;
    _rested();
    _settle();
  }

  void _rested() {
    _rest?.cancel();
    _rest = Timer(readingRest, _settle);
  }

  void _pointed(PointerEvent event) {
    if (event is PointerDownEvent ||
        event is PointerUpEvent ||
        event is PointerSignalEvent ||
        event is PointerPanZoomStartEvent) {
      touched();
    }
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    _front = state == AppLifecycleState.resumed;
    if (_front) touched();
    _settle();
  }

  void _settle() {
    if (!_front || _needs.isEmpty) {
      _rest?.cancel();
      _rest = null;
    }
    final on = screenStaysOn(
      front: _front,
      touchedLately: _rest?.isActive ?? false,
      needs: _needs.values,
    );
    if (on == _on) return;
    _on = on;
    unawaited(screen.stayOn(on: on));
  }

  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    GestureBinding.instance.pointerRouter.removeGlobalRoute(_pointed);
    _needs.clear();
    _settle();
  }
}

class AwakeScope extends StatefulWidget {
  const AwakeScope({required this.screen, required this.child, super.key});
  final DeviceScreen screen;
  final Widget child;

  static ScreenAwake? of(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<_Awake>()?.awake;

  @override
  State<AwakeScope> createState() => _AwakeScopeState();
}

class _AwakeScopeState extends State<AwakeScope> {
  late final ScreenAwake awake;

  @override
  void initState() {
    super.initState();
    awake = ScreenAwake(widget.screen);
  }

  @override
  void dispose() {
    awake.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => _Awake(awake, child: widget.child);
}

class _Awake extends InheritedWidget {
  const _Awake(this.awake, {required super.child});
  final ScreenAwake awake;

  @override
  bool updateShouldNotify(_Awake oldWidget) => awake != oldWidget.awake;
}

class StaysAwake extends StatefulWidget {
  const StaysAwake({
    required this.watch,
    required this.need,
    required this.child,
    this.turn,
    super.key,
  });
  final Listenable? watch;
  final ScreenNeed? Function() need;
  final Object? Function()? turn;
  final Widget child;

  @override
  State<StaysAwake> createState() => _StaysAwakeState();
}

class _StaysAwakeState extends State<StaysAwake> {
  ScreenAwake? awake;
  Object? turn;
  bool shown = false, _remote = false;

  @override
  void initState() {
    super.initState();
    widget.watch?.addListener(_follow);
    turn = widget.turn?.call();
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final found = AwakeScope.of(context);
    if (found != awake) awake?.need(this, null);
    awake = found;
    shown = TickerMode.valuesOf(context).enabled;
    final remote = displayOf(context).couch;
    if (remote != _remote) {
      _remote = remote;
      remote
          ? HardwareKeyboard.instance.addHandler(_keyed)
          : HardwareKeyboard.instance.removeHandler(_keyed);
    }
    _follow();
  }

  @override
  void didUpdateWidget(StaysAwake oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (widget.watch != oldWidget.watch) {
      oldWidget.watch?.removeListener(_follow);
      widget.watch?.addListener(_follow);
    }
    _follow();
  }

  bool _keyed(KeyEvent event) {
    if (shown && event is KeyDownEvent) awake?.touched();
    return false;
  }

  void _follow() {
    awake?.need(this, shown ? widget.need() : null);
    final now = widget.turn?.call();
    if (now == turn) return;
    turn = now;
    if (shown) awake?.touched();
  }

  @override
  void dispose() {
    if (_remote) HardwareKeyboard.instance.removeHandler(_keyed);
    widget.watch?.removeListener(_follow);
    awake?.need(this, null);
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => widget.child;
}
