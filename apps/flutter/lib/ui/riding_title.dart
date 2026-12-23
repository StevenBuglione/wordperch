import 'package:flutter/widgets.dart';

class RidingTitles extends StatefulWidget {
  const RidingTitles({required this.child, super.key});
  final Widget child;

  @override
  State<RidingTitles> createState() => _RidingTitlesState();
}

class _RidingTitlesState extends State<RidingTitles> {
  final offset = ValueNotifier<double>(0);

  bool _follow(ScrollMetrics metrics, int depth) {
    if (depth == 0 && metrics.axis == Axis.vertical) {
      offset.value = metrics.pixels;
    }
    return false;
  }

  @override
  void dispose() {
    offset.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) =>
      NotificationListener<ScrollMetricsNotification>(
        onNotification: (note) => _follow(note.metrics, note.depth),
        child: NotificationListener<ScrollUpdateNotification>(
          onNotification: (note) => _follow(note.metrics, note.depth),
          child: _Ride(offset, child: widget.child),
        ),
      );
}

class _Ride extends InheritedWidget {
  const _Ride(this.offset, {required super.child});
  final ValueNotifier<double> offset;

  @override
  bool updateShouldNotify(_Ride old) => old.offset != offset;
}

class RidingTitle extends StatelessWidget {
  const RidingTitle(this.child, {super.key});
  final Widget child;

  static const gone = 96.0;

  @override
  Widget build(BuildContext context) {
    final ride = context.dependOnInheritedWidgetOfExactType<_Ride>();
    if (ride == null) return child;
    return ValueListenableBuilder(
      valueListenable: ride.offset,
      child: child,
      builder: (context, offset, child) => Transform.translate(
        offset: Offset(0, -offset.clamp(-double.infinity, gone)),
        child: Visibility.maintain(visible: offset < gone, child: child!),
      ),
    );
  }
}
