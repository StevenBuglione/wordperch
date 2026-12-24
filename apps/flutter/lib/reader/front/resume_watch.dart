import 'package:flutter/scheduler.dart';
import 'package:flutter/widgets.dart';

import '../../ui/top_row.dart';
import '../library_session.dart';
import '../portrait_dock.dart';

class ResumeWatch extends StatefulWidget {
  const ResumeWatch(this.session, this.book, {required this.child, super.key});
  final LibrarySession session;
  final String book;
  final Widget child;

  static const slack = 6.0;

  @override
  State<ResumeWatch> createState() => _ResumeWatchState();
}

class _ResumeWatchState extends State<ResumeWatch> {
  ScrollPosition? _scroll;
  Animation<double>? _cover;
  bool _fronted = true, _asked = false;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final scroll = Scrollable.maybeOf(context)?.position;
    if (scroll != _scroll) {
      _scroll?.removeListener(_look);
      _scroll = scroll?..addListener(_look);
    }
    final route = ModalRoute.of(context);
    final cover = route?.secondaryAnimation;
    if (cover != _cover) {
      _cover?.removeListener(_look);
      _cover = cover?..addListener(_look);
    }
    _fronted =
        TickerMode.valuesOf(context).enabled && (route?.isCurrent ?? true);
    _look();
  }

  @override
  void didUpdateWidget(ResumeWatch oldWidget) {
    super.didUpdateWidget(oldWidget);
    _look();
  }

  @override
  void dispose() {
    _scroll?.removeListener(_look);
    _cover?.removeListener(_look);
    final shown = widget.session.resumeShown, book = widget.book;
    SchedulerBinding.instance.addPostFrameCallback((_) {
      if (shown.value == book) shown.value = null;
    });
    super.dispose();
  }

  void _look() {
    if (_asked) return;
    _asked = true;
    SchedulerBinding.instance
      ..addPostFrameCallback((_) {
        _asked = false;
        if (mounted) _tell();
      })
      ..ensureVisualUpdate();
  }

  bool _onScreen(bool before) {
    final box = context.findRenderObject();
    if (!_fronted ||
        !(_cover?.isDismissed ?? true) ||
        box is! RenderBox ||
        !box.hasSize) {
      return false;
    }
    final middle = box.localToGlobal(box.size.center(Offset.zero)).dy;
    final view = MediaQueryData.fromView(View.of(context));
    final top = view.viewPadding.top + TopRow.least;
    final edge = before ? 0 : ResumeWatch.slack;
    final floor =
        view.size.height -
        PortraitDock.floor(view.viewPadding.bottom) -
        PortraitDock.tabs;
    return middle > top + edge && middle < floor - edge;
  }

  void _tell() {
    final shown = widget.session.resumeShown;
    shown.value = _onScreen(shown.value == widget.book) ? widget.book : null;
  }

  @override
  Widget build(BuildContext context) => widget.child;
}
