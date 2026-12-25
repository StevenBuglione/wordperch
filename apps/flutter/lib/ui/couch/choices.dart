import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

import 'bands.dart';
import 'follow.dart';
import 'lane.dart';

class CouchChoices extends StatefulWidget {
  const CouchChoices({
    required this.memory,
    required this.names,
    required this.cell,
    required this.open,
    this.chosen,
    this.reached,
    this.space = 20,
    super.key,
  });
  final Object memory;
  final List<String> names;
  final CouchCell cell;
  final ValueChanged<int> open;
  final ValueChanged<int>? reached;
  final int? chosen;
  final double space;

  @override
  State<CouchChoices> createState() => _CouchChoicesState();
}

class _CouchChoicesState extends LaneState<CouchChoices> {
  @override
  int get count => widget.names.length;
  @override
  Object get memory => widget.memory;
  @override
  bool get first => false;
  @override
  bool get holds => false;
  @override
  int get pace => 130;
  @override
  void open(int index) => widget.open(index);
  @override
  void hold(BuildContext cell, int index) {}

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    at = widget.chosen ?? at;
  }

  @override
  void didUpdateWidget(CouchChoices oldWidget) {
    super.didUpdateWidget(oldWidget);
    at = widget.chosen ?? at;
  }

  @override
  double? get place {
    if (!mounted) return null;
    final box = context.findRenderObject();
    if (box is! RenderBox || !box.attached || !box.hasSize) return null;
    return RenderAbstractViewport.maybeOf(
      box,
    )?.getOffsetToReveal(box, 0).offset;
  }

  @override
  int nearest(double across, {required bool down}) =>
      widget.chosen ?? at.clamp(0, count - 1);

  @override
  KeyEventResult arrow(LogicalKeyboardKey key, {required bool quick}) {
    if (!CouchKeys.sideways(key)) return leave(key);
    final next = at + (key == LogicalKeyboardKey.arrowRight ? 1 : -1);
    if (next < 0 || next >= count) {
      return quick ? KeyEventResult.handled : leave(key);
    }
    bands?.turned();
    go(next, quick: false);
    widget.reached?.call(next);
    return KeyEventResult.handled;
  }

  @override
  void moved(int from, {required bool quick}) {
    final scroll = Scrollable.maybeOf(context, axis: Axis.vertical);
    if (scroll != null) Follow.to(scroll.context, scroll.position, 0);
  }

  @override
  Widget build(BuildContext context) => held(
    Row(
      mainAxisSize: MainAxisSize.min,
      spacing: widget.space,
      children: [
        for (var i = 0; i < count; i++)
          cell(
            i,
            widget.names[i],
            (context) => widget.cell(context, i),
            chosen: widget.chosen == null ? null : widget.chosen == i,
          ),
      ],
    ),
  );
}
