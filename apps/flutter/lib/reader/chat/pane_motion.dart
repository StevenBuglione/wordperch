import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../kit.dart';

class PaneMotion {
  PaneMotion(TickerProvider vsync)
    : level = AnimationController(vsync: vsync, upperBound: 2);
  final AnimationController level;
  bool dragging = false;
  double _origin = 1;
  double _delta = 0;

  void dispose() => level.dispose();

  void move(BuildContext context, double target, {VoidCallback? after}) {
    dragging = false;
    if (MediaQuery.disableAnimationsOf(context) || level.value == target) {
      level.value = target;
      after?.call();
      return;
    }
    final duration = target < level.value ? 235 : 315;
    unawaited(
      level
          .animateTo(
            target,
            duration: motion(context, duration),
            curve: Curves.easeOutCubic,
          )
          .then<void>((_) => after?.call()),
    );
  }

  void begin(double height) {
    if (height <= 0) return;
    level.stop();
    dragging = true;
    _origin = level.value;
    _delta = 0;
  }

  bool anchored = false;

  double rest(Size size) {
    if (size.width >= 600 && size.height > 900) return .47;
    if (!anchored || size.width >= 600 || size.height <= size.width) return .28;
    final room = size.height - 522;
    return (room / size.height).clamp(.16, .41);
  }

  void update(BuildContext context, double dy, double height) {
    if (!dragging || height <= 0) return;
    _delta += dy;
    if (MediaQuery.disableAnimationsOf(context)) return;
    final y = rest(Size(MediaQuery.sizeOf(context).width, height));
    final originTop = _origin < 1 ? 1 - (1 - y) * _origin : y * (2 - _origin);
    final top = (originTop + _delta / height).clamp(0.0, 1.0);
    level.value = (top <= y ? 2 - top / y : (1 - top) / (1 - y)).clamp(
      0.0,
      2.0,
    );
  }

  void finish(
    BuildContext context,
    bool full,
    double? speed,
    ValueChanged<bool> resize,
    VoidCallback minimize,
  ) {
    if (!dragging) return;
    dragging = false;
    if (speed != null && (speed > 550 || speed > -160 && _delta > 75)) {
      if (full) {
        resize(false);
      } else {
        minimize();
      }
    } else if (!full &&
        speed != null &&
        (speed < -550 || speed < 160 && _delta < -62)) {
      resize(true);
    } else {
      move(context, full ? 2 : 1);
    }
  }

  Rect dock(Size view, double width, {required bool fromLeft}) {
    final extent =
        width + (view.width - width) * (level.value - 1).clamp(0.0, 1.0);
    final visible = extent * level.value.clamp(0.0, 1.0);
    return Rect.fromLTWH(
      fromLeft ? visible - extent : view.width - visible,
      0,
      extent,
      view.height,
    );
  }

  Rect place(Rect open, Size view, {required bool sheet}) {
    if (!sheet || view.height < 260) return open;
    final t = level.value;
    final y = view.height * rest(view);
    final top = t < 1 ? view.height - (view.height - y) * t : y * (2 - t);
    return Rect.fromLTWH(0, top, view.width, view.height - (t < 1 ? y : top));
  }
}
