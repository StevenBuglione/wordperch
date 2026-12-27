import 'package:flutter/widgets.dart';

import 'adaptive.dart';
import 'clear_top.dart';
import 'faded_glass.dart';
import 'motion.dart';
import 'standing_title.dart';

class StillTop extends InheritedWidget {
  const StillTop(this.still, {required super.child, super.key});
  final bool still;

  static bool of(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<StillTop>()?.still ?? false;

  @override
  bool updateShouldNotify(StillTop old) => old.still != still;
}

class RidingTitles extends StatefulWidget {
  const RidingTitles({required this.child, super.key});
  final Widget child;

  @override
  State<RidingTitles> createState() => _RidingTitlesState();
}

class _RidingTitlesState extends State<RidingTitles> {
  final offset = ValueNotifier<double>(0);
  final large = LargeTitles();
  final laidOut = ValueNotifier<int>(0);
  var _asked = false;

  void _lookAgain() {
    if (_asked) return;
    _asked = true;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      _asked = false;
      if (mounted) laidOut.value++;
    });
  }

  bool _follow(ScrollMetrics metrics, int depth) {
    if (depth == 0 && metrics.axis == Axis.vertical) {
      offset.value = hiddenAbove(metrics);
      _lookAgain();
    }
    return false;
  }

  @override
  void dispose() {
    offset.dispose();
    laidOut.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) =>
      NotificationListener<ScrollMetricsNotification>(
        onNotification: (note) => _follow(note.metrics, note.depth),
        child: NotificationListener<ScrollUpdateNotification>(
          onNotification: (note) => _follow(note.metrics, note.depth),
          child: _Ride(
            offset,
            laidOut,
            large,
            child: TitleStand(child: widget.child),
          ),
        ),
      );
}

class _Ride extends InheritedWidget {
  const _Ride(this.offset, this.laidOut, this.large, {required super.child});
  final ValueNotifier<double> offset;
  final ValueNotifier<int> laidOut;
  final LargeTitles large;

  @override
  bool updateShouldNotify(_Ride old) =>
      old.offset != offset || old.large != large;
}

class RidingTitle extends StatelessWidget {
  const RidingTitle(this.child, {this.hold = 0, super.key});
  final Widget child;
  final double hold;

  static const gone = 36.0;

  @override
  Widget build(BuildContext context) {
    final ride = context.dependOnInheritedWidgetOfExactType<_Ride>();
    if (ride == null) return child;
    return ValueListenableBuilder(
      valueListenable: ride.offset,
      child: TitleShown(0, child: child),
      builder: (context, offset, child) {
        final ridden = offset * (1 - hold);
        return Transform.translate(
          offset: Offset(0, -ridden.clamp(-double.infinity, gone)),
          child: Visibility.maintain(
            visible: ridden < gone,
            child: ExcludeSemantics(
              excluding: ridden >= gone,
              child: Opacity(
                opacity: (1 - ridden / gone).clamp(0.0, 1.0),
                child: child,
              ),
            ),
          ),
        );
      },
    );
  }
}

class LeavingRow extends StatelessWidget {
  const LeavingRow(this.child, {super.key});
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final ride = context.dependOnInheritedWidgetOfExactType<_Ride>();
    if (ride == null) return child;
    return ValueListenableBuilder(
      valueListenable: ride.offset,
      child: child,
      builder: (context, offset, child) {
        final left = (1 - offset / RidingTitle.gone).clamp(0.0, 1.0);
        return IgnorePointer(
          ignoring: left == 0,
          child: ExcludeFocus(
            excluding: left == 0,
            child: ExcludeSemantics(
              excluding: left == 0,
              child: FadedGlass(left, child: child!),
            ),
          ),
        );
      },
    );
  }
}

class SettledTitle extends StatelessWidget {
  const SettledTitle(this.child, {this.hold = 0, super.key});
  final Widget child;
  final double hold;

  @override
  Widget build(BuildContext context) {
    final ride = context.dependOnInheritedWidgetOfExactType<_Ride>();
    if (ride == null || displayOf(context).short) {
      return const SizedBox.shrink();
    }
    return ValueListenableBuilder(
      valueListenable: ride.offset,
      child: child,
      builder: (context, offset, child) {
        final shown = ((offset * (1 - hold) - 28) / 20).clamp(0.0, 1.0);
        return IgnorePointer(
          child: ExcludeSemantics(
            excluding: shown < 1,
            child: Opacity(
              opacity: shown,
              child: TitleShown(shown, child: child!),
            ),
          ),
        );
      },
    );
  }
}

class LargeTitles {
  final here = <BuildContext>{};
  bool metBefore = false, passed = false;

  void arrive(BuildContext title) {
    here.add(title);
    metBefore = true;
  }

  void leave(BuildContext title) => here.remove(title);
}

class LargeTitle extends StatefulWidget {
  const LargeTitle(this.child, {super.key});
  final Widget child;

  @override
  State<LargeTitle> createState() => _LargeTitleState();
}

class _LargeTitleState extends State<LargeTitle> {
  LargeTitles? _large;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _large?.leave(context);
    _large = context.dependOnInheritedWidgetOfExactType<_Ride>()?.large
      ?..arrive(context);
  }

  @override
  void dispose() {
    _large?.leave(context);
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => widget.child;
}

class RidingBar extends StatefulWidget {
  const RidingBar({required this.leaving, required this.held, super.key});
  final Widget leaving, held;

  @override
  State<RidingBar> createState() => _RidingBarState();
}

class _RidingBarState extends State<RidingBar> {
  final _leaving = GlobalKey();

  double get _away => switch (_leaving.currentContext?.findRenderObject()) {
    final RenderBox box when box.hasSize => box.size.height,
    _ => 0,
  };

  @override
  Widget build(BuildContext context) {
    final ride = context.dependOnInheritedWidgetOfExactType<_Ride>();
    final bar = Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        KeyedSubtree(key: _leaving, child: LeavingRow(widget.leaving)),
        Standing(widget.held, reaches: false),
      ],
    );
    if (ride == null) return bar;
    return ValueListenableBuilder(
      valueListenable: ride.offset,
      child: bar,
      builder: (context, offset, child) => Transform.translate(
        offset: Offset(0, -offset.clamp(-double.infinity, _away)),
        child: child,
      ),
    );
  }
}

class ArrivingTitle extends StatelessWidget {
  const ArrivingTitle(this.child, {required this.under, super.key});
  final Widget child;
  final double under;

  static bool _placed(RenderObject box) {
    for (var above = box.parent; above != null; above = above.parent) {
      if (above is RenderBox && !above.hasSize) return false;
    }
    return true;
  }

  bool _passed(_Ride ride) {
    if (ride.offset.value <= 0) return false;
    for (final title in ride.large.here) {
      final box = title.findRenderObject();
      if (box is! RenderBox || !box.attached || !box.hasSize) continue;
      if (!_placed(box)) return ride.large.passed;
      final bottom = box.localToGlobal(Offset(0, box.size.height)).dy;
      return ride.large.passed = bottom < under;
    }
    return ride.large.metBefore;
  }

  @override
  Widget build(BuildContext context) {
    final ride = context.dependOnInheritedWidgetOfExactType<_Ride>();
    if (ride == null || displayOf(context).short) {
      return const SizedBox.shrink();
    }
    return ValueListenableBuilder(
      valueListenable: ride.laidOut,
      child: child,
      builder: (context, _, child) {
        final passed = _passed(ride);
        return IgnorePointer(
          child: ExcludeSemantics(
            excluding: !passed,
            child: TweenAnimationBuilder<double>(
              tween: Tween(end: passed ? 1 : 0),
              duration: motion(context, 180),
              child: child,
              builder: (_, shown, child) => Opacity(
                opacity: shown,
                child: TitleShown(shown, child: child!),
              ),
            ),
          ),
        );
      },
    );
  }
}
