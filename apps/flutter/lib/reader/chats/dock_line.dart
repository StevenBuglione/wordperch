import 'dart:math' as math;

import 'package:flutter/widgets.dart';

import '../../ui/adaptive.dart';
import '../../ui/motion.dart';
import '../composer/desk.dart';
import '../phone_chrome.dart';
import '../portrait_dock.dart';

class DockLine extends InheritedWidget {
  const DockLine(
    this.desk, {
    required this.safeBottom,
    required super.child,
    this.raised = false,
    super.key,
  });
  final ChatDesk desk;
  final double safeBottom;
  final bool raised;

  static bool around(BuildContext context) =>
      context.getInheritedWidgetOfExactType<DockLine>() != null;

  static DockLine _of(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<DockLine>()!;

  static double topOf(BuildContext context, {bool composing = true}) {
    final line = _of(context);
    if (displayOf(context).roomy) {
      return PhoneChrome.clearanceOf(context) +
          (composing ? line.desk.height.value + 6 + line.desk.above.value : 0);
    }
    final below = PhoneChrome.clearanceOf(context) > 0 ? line.safeBottom : 0.0;
    return below +
        (composing
            ? math.max(PortraitDock.tabs, line.desk.height.value + 6) +
                  line.desk.above.value
            : line.raised
            ? PortraitDock.expanded
            : PortraitDock.tabs);
  }

  @override
  bool updateShouldNotify(DockLine old) =>
      old.desk != desk || old.safeBottom != safeBottom || old.raised != raised;
}

class DockTop extends StatelessWidget {
  const DockTop(this.builder, {super.key});
  final Widget Function(BuildContext context, double top) builder;

  @override
  Widget build(BuildContext context) {
    final line = DockLine._of(context);
    return DockRoom(
      (context, top) => TweenAnimationBuilder<double>(
        tween: Tween(end: top),
        duration: motion(context, 260),
        curve: curve,
        builder: (context, top, _) => ValueListenableBuilder(
          valueListenable: line.desk.fold,
          builder: (context, fold, _) => builder(
            context,
            line.raised && !line.desk.writing.value
                ? top - PortraitDock.lift + PortraitDock.player(fold).bottom
                : top,
          ),
        ),
      ),
    );
  }
}

class DockRoom extends StatelessWidget {
  const DockRoom(this.builder, {super.key});
  static const rest = 28.0;
  final Widget Function(BuildContext context, double top) builder;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: Listenable.merge([
      DockLine._of(context).desk.reach,
      DockLine._of(context).desk.writing,
    ]),
    builder: (context, _) => builder(
      context,
      DockLine.topOf(
        context,
        composing: DockLine._of(context).desk.writing.value,
      ),
    ),
  );
}
