import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

mixin ClosesOverHints<T> on ModalRoute<T> {
  bool _hinted = false;

  @override
  void install() {
    super.install();
    HardwareKeyboard.instance.addHandler(_notice);
    FocusManager.instance.addEarlyKeyEventHandler(_close);
  }

  @override
  void dispose() {
    HardwareKeyboard.instance.removeHandler(_notice);
    FocusManager.instance.removeEarlyKeyEventHandler(_close);
    super.dispose();
  }

  bool _notice(KeyEvent event) {
    _hinted =
        event is KeyDownEvent &&
        event.logicalKey == LogicalKeyboardKey.escape &&
        isCurrent &&
        Tooltip.dismissAllToolTips();
    return false;
  }

  KeyEventResult _close(KeyEvent event) {
    if (!_hinted) return KeyEventResult.ignored;
    _hinted = false;
    unawaited(navigator?.maybePop());
    return KeyEventResult.handled;
  }
}
