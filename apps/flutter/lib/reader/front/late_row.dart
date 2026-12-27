import 'package:flutter/rendering.dart';
import 'package:flutter/scheduler.dart';
import 'package:material_ui/material_ui.dart';

class LateRow extends StatefulWidget {
  const LateRow(this.arrives, this.ready, this.row, {super.key});
  final Listenable arrives;
  final bool Function() ready;
  final WidgetBuilder row;

  @override
  State<LateRow> createState() => _LateRowState();
}

class _LateRowState extends State<LateRow> {
  bool _shown = false;
  ScrollPosition? _scroll;

  @override
  void initState() {
    super.initState();
    widget.arrives.addListener(_look);
    _look();
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final scroll = Scrollable.maybeOf(context, axis: Axis.vertical)?.position;
    if (scroll == _scroll) return;
    _scroll?.removeListener(_look);
    _scroll = scroll?..addListener(_look);
  }

  void _look() {
    if (_shown || !widget.ready()) return;
    SchedulerBinding.instance
      ..addPostFrameCallback((_) {
        if (mounted && !_shown && _belowTheScreen) {
          setState(() => _shown = true);
        }
      })
      ..ensureVisualUpdate();
  }

  bool get _belowTheScreen {
    final place = context.findRenderObject();
    if (place is! RenderBox || !place.hasSize) return false;
    final RenderObject? page = RenderAbstractViewport.maybeOf(place);
    return page is RenderBox &&
        place.localToGlobal(Offset.zero, ancestor: page).dy >= page.size.height;
  }

  @override
  void dispose() {
    widget.arrives.removeListener(_look);
    _scroll?.removeListener(_look);
    super.dispose();
  }

  @override
  Widget build(BuildContext context) =>
      _shown ? widget.row(context) : const SizedBox(width: double.infinity);
}
