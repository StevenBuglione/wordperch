import 'package:flutter/rendering.dart' show ScrollDirection;
import 'package:flutter/widgets.dart';

import '../ui/adaptive.dart';

class DockScroll {
  bool compact = false;
  double _travel = 0;
  void resetTravel() => _travel = 0;
  void restore() {
    compact = false;
    resetTravel();
  }

  bool update(
    BuildContext context,
    ScrollUpdateNotification event, {
    required bool hasPlayer,
  }) {
    if (event.depth != 0 ||
        event.metrics.axis != Axis.vertical ||
        event.metrics.outOfRange ||
        !displayOf(context).mobile ||
        MediaQuery.accessibleNavigationOf(context) ||
        MediaQuery.viewInsetsOf(context).bottom > 0) {
      return false;
    }
    if (!hasPlayer) {
      restore();
      return false;
    }
    if (event.dragDetails == null) {
      final origin = event.context;
      if (origin == null) return false;
      final scrollable = Scrollable.maybeOf(origin);
      if (scrollable == null ||
          scrollable.position.userScrollDirection == ScrollDirection.idle) {
        return false;
      }
    }
    final delta = event.scrollDelta ?? 0;
    _travel = (_travel.sign == delta.sign ? _travel : 0) + delta;
    if (!compact && _travel >= 32 && event.metrics.extentBefore > 48) {
      compact = true;
      return true;
    } else if (compact && (_travel <= -16 || event.metrics.extentBefore <= 4)) {
      restore();
      return true;
    }
    return false;
  }
}
