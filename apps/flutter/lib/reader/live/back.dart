import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

import '../navigation.dart';

class LiveBack {
  LiveBack(this.leave);
  final VoidCallback leave;
  ReaderNavigation? _pages;
  NavigatorState? _navigator;
  bool _covering = false;
  BuildContext? get page => _navigator?.context;

  void over(BuildContext context) {
    _navigator = Navigator.of(context, rootNavigator: true);
    _pages = ReaderNavigation.of(_navigator!.context);
  }

  void cover({required bool whole}) {
    if (whole == _covering) return;
    _covering = whole;
    _pages?.cover(whole ? leave : null);
    if (whole) {
      FocusManager.instance.addEarlyKeyEventHandler(_key);
    } else {
      FocusManager.instance.removeEarlyKeyEventHandler(_key);
    }
    _tellAndroid();
  }

  void close() {
    _navigator = null;
    cover(whole: false);
  }

  KeyEventResult _key(KeyEvent event) {
    if (event.logicalKey != LogicalKeyboardKey.escape) {
      return KeyEventResult.ignored;
    }
    if (event is KeyDownEvent) leave();
    return KeyEventResult.handled;
  }

  void _tellAndroid() {
    final pages = _navigator;
    if (defaultTargetPlatform != TargetPlatform.android ||
        pages == null ||
        !pages.mounted) {
      return;
    }
    Route<dynamic>? top;
    pages.popUntil((route) {
      top = route;
      return true;
    });
    NavigationNotification(
      canHandlePop:
          _covering ||
          pages.canPop() ||
          top?.popDisposition == RoutePopDisposition.doNotPop,
    ).dispatch(pages.context);
  }
}
