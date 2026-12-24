import 'dart:async';

import 'package:flutter/gestures.dart';
import 'package:flutter/widgets.dart';

class Shades extends NavigatorObserver {
  final _open = <ModalRoute<dynamic>>[];

  Iterable<ModalRoute<dynamic>> get _above {
    final covering = _open.lastIndexWhere(
      (route) => route.opaque && (route.animation?.isCompleted ?? true),
    );
    return _open.skip(covering + 1);
  }

  bool holds(Set<HitTestTarget> touched) => _above.any(
    (route) =>
        route.barrierColor != null &&
        touched.contains(route.subtreeContext?.findRenderObject()),
  );

  Color over(Color page) {
    var seen = page;
    for (final route in _above) {
      final shade = route.barrierColor;
      if (shade == null) continue;
      final shown = route.barrierCurve.transform(
        (route.animation?.value ?? 1).clamp(0, 1),
      );
      seen = Color.alphaBlend(shade.withValues(alpha: shade.a * shown), seen);
    }
    return seen;
  }

  @override
  void didPush(Route<dynamic> route, Route<dynamic>? previousRoute) {
    if (route is ModalRoute) _open.add(route);
  }

  @override
  void didPop(Route<dynamic> route, Route<dynamic>? previousRoute) {
    if (route is! ModalRoute) return;
    unawaited(route.completed.whenComplete(() => _open.remove(route)));
  }

  @override
  void didRemove(Route<dynamic> route, Route<dynamic>? previousRoute) =>
      _open.remove(route);

  @override
  void didReplace({Route<dynamic>? newRoute, Route<dynamic>? oldRoute}) {
    final at = _open.indexWhere((route) => route == oldRoute);
    if (at >= 0) _open.removeAt(at);
    if (newRoute is ModalRoute) {
      _open.insert(at < 0 ? _open.length : at, newRoute);
    }
  }
}
