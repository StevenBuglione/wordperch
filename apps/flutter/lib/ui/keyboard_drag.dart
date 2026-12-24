import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

class KeyboardDrag extends StatefulWidget {
  const KeyboardDrag(this.child, {super.key});
  final Widget child;

  static bool get follows =>
      !kIsWeb && defaultTargetPlatform == TargetPlatform.iOS;

  static Widget from(BuildContext context, Widget child) {
    final drag = follows
        ? context.findAncestorStateOfType<KeyboardDragState>()
        : null;
    if (drag == null) return child;
    return Listener(
      onPointerDown: drag.press,
      onPointerMove: drag.move,
      onPointerUp: drag.lift,
      onPointerCancel: drag.lift,
      child: child,
    );
  }

  @override
  State<KeyboardDrag> createState() => KeyboardDragState();
}

class KeyboardDragState extends State<KeyboardDrag>
    with SingleTickerProviderStateMixin {
  late final settle = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 250),
  )..addListener(_settling);
  int? _finger;
  double _whole = 0, _from = 0, _to = 0, _last = 0;
  double? _held;
  bool _down = false;
  Timer? _patience;

  static const _patient = Duration(milliseconds: 500);

  double get _real => MediaQuery.viewInsetsOf(context).bottom;

  void press(PointerDownEvent event) {
    if (_finger != null || _held != null || _real < 120) return;
    _finger = event.pointer;
    _whole = _real;
    _last = event.position.dy;
  }

  void move(PointerMoveEvent event) {
    if (event.pointer != _finger) return;
    final y = event.position.dy;
    if (y != _last) _down = y > _last;
    _last = y;
    final left = MediaQuery.sizeOf(context).height - y;
    if (_held == null && left >= _whole) return;
    _tell('Move', y);
    setState(() => _held = left.clamp(0, _whole));
  }

  void lift(PointerEvent event) {
    if (event.pointer != _finger) return;
    _finger = null;
    final held = _held;
    if (held == null) return;
    _tell('Up', event.position.dy);
    _from = held;
    _to = _down ? 0 : _whole;
    unawaited(settle.forward(from: 0).whenComplete(_landed));
  }

  void _tell(String what, double y) => unawaited(
    SystemChannels.textInput
        .invokeMethod<void>(
          'TextInput.onPointer${what}ForInteractiveKeyboard',
          {'pointerY': y},
        )
        .catchError((Object _) => null),
  );

  void _settling() => setState(
    () => _held =
        _from + (_to - _from) * Curves.easeOutCubic.transform(settle.value),
  );

  void _landed() {
    if (!mounted) return;
    if (_to == 0) FocusManager.instance.primaryFocus?.unfocus();
    _patience = Timer(_patient, _release);
    if (_met) _release();
  }

  bool get _met => _patience != null && (_real - _to).abs() < 1;

  void _release() {
    if (mounted) setState(_letGo);
  }

  void _letGo() {
    _patience?.cancel();
    _patience = null;
    _held = null;
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (_met) _letGo();
  }

  @override
  void dispose() {
    _patience?.cancel();
    settle.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final data = MediaQuery.of(context);
    final held = _held;
    return MediaQuery(
      data: held == null
          ? data
          : data.copyWith(
              viewInsets: data.viewInsets.copyWith(bottom: held),
              padding: data.padding.copyWith(
                bottom: math.max(0, data.viewPadding.bottom - held),
              ),
            ),
      child: widget.child,
    );
  }
}
