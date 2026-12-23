import 'dart:math' as math;

import 'package:flutter/widgets.dart';

import '../../ui/motion.dart';
import '../../ui/tones.dart';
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
    final below = PhoneChrome.clearanceOf(context) > 0 ? line.safeBottom : 0.0;
    return below +
        (composing
            ? math.max(PortraitDock.tabs, line.desk.height.value + 6)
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
                ? top - PortraitDock.lift + PortraitDock.player(0, fold).bottom
                : top,
          ),
        ),
      ),
    );
  }
}

class DockRoom extends StatelessWidget {
  const DockRoom(this.builder, {super.key});
  final Widget Function(BuildContext context, double top) builder;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: Listenable.merge([
      DockLine._of(context).desk.height,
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

class DockEdge extends StatelessWidget {
  const DockEdge({super.key});

  static const reach = 28.0, rest = 40.0;

  static Widget? within(BuildContext context) =>
      DockLine.around(context) ? const DockEdge() : null;

  @override
  Widget build(BuildContext context) {
    final below = PhoneChrome.backgroundOf(context).bottom;
    final page = Tones.of(context).navigationCanvas;
    return Positioned.fill(
      bottom: -below,
      child: IgnorePointer(
        child: DockTop(
          (context, top) => Align(
            alignment: Alignment.bottomCenter,
            child: SizedBox(
              width: double.infinity,
              height: below + top + reach,
              child: DecoratedBox(
                decoration: BoxDecoration(
                  gradient: LinearGradient(
                    begin: Alignment.bottomCenter,
                    end: Alignment.topCenter,
                    colors: [
                      for (final cover in const [1.0, 1.0, .82, .34, .08, 0.0])
                        page.withValues(alpha: cover),
                    ],
                    stops: [
                      0,
                      for (final up in const [2.0, 8.0, 16.0, 23.0, reach])
                        (below + top + up) / (below + top + reach),
                    ],
                  ),
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}
