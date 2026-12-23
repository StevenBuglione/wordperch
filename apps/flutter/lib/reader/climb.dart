import 'dart:async';

import 'package:flutter/widgets.dart';

import '../ui/motion.dart';
import 'dock_scroll.dart';

bool climb(BuildContext root) {
  final tall = MediaQuery.sizeOf(root).height * .4;
  ScrollPosition? found;
  DockScrollState? dock;
  void look(Element element) {
    if (found != null || element.widget is KeepsPlace) return;
    if (element is StatefulElement) {
      final state = element.state;
      if (state is ScrollableState &&
          _faces(element) &&
          axisDirectionToAxis(state.axisDirection) == Axis.vertical &&
          state.position.hasContentDimensions &&
          state.position.viewportDimension > tall) {
        found = state.position;
        dock = DockScroll.maybeOf(element);
        return;
      }
    }
    element.visitChildren(look);
  }

  root.visitChildElements(look);
  final position = found;
  if (position == null) return false;
  dock?.reset();
  final top = axisDirectionIsReversed(position.axisDirection)
      ? position.maxScrollExtent
      : position.minScrollExtent;
  if ((position.pixels - top).abs() < 1) return false;
  final time = motion(root, 480);
  if (time == Duration.zero) {
    position.jumpTo(top);
  } else {
    unawaited(
      position.animateTo(top, duration: time, curve: Curves.easeOutQuart),
    );
  }
  return true;
}

bool _faces(BuildContext context) =>
    TickerMode.valuesOf(context).enabled &&
    (ModalRoute.of(context)?.isCurrent ?? true);

class KeepsPlace extends StatelessWidget {
  const KeepsPlace({required this.child, super.key});
  final Widget child;

  @override
  Widget build(BuildContext context) => child;
}

class ClockTap extends StatefulWidget {
  const ClockTap({required this.child, super.key});
  final Widget child;

  @override
  State<ClockTap> createState() => _ClockTapState();
}

class _ClockTapState extends State<ClockTap> with WidgetsBindingObserver {
  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    super.dispose();
  }

  @override
  void handleStatusBarTap() => climb(context);

  @override
  Widget build(BuildContext context) => widget.child;
}
