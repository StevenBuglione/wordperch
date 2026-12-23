import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../domain/ties.dart';
import '../haptics.dart';
import 'copy.dart';
import 'glide.dart';
import 'look.dart';
import 'ties_painter.dart';
import 'ties_row.dart';

class TiesPicture extends StatefulWidget {
  const TiesPicture({
    required this.nodes,
    required this.links,
    required this.focus,
    required this.ring,
    required this.blanks,
    required this.lit,
    this.title,
    super.key,
  });
  final List<TieNode> nodes;
  final List<TieLink> links;
  final String? focus, title;
  final bool ring;
  final Set<String> blanks, lit;

  @override
  State<TiesPicture> createState() => _TiesPictureState();
}

class _TiesPictureState extends State<TiesPicture>
    with TickerProviderStateMixin {
  late final glide = Glide<Object>(this);
  List<String> order = const [];
  bool started = false;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (started) return;
    started = true;
    _aim();
  }

  @override
  void didUpdateWidget(TiesPicture old) {
    super.didUpdateWidget(old);
    _aim();
  }

  @override
  void dispose() {
    glide.dispose();
    super.dispose();
  }

  void _aim() {
    final scope = StageScope.of(context);
    final before = order.toSet();
    order = tieOrder(widget.nodes, widget.focus, order, ring: widget.ring);
    final next = <Object, double>{};
    final entering = <Object, double>{};
    final waits = <Object, double>{};
    var fresh = 0;
    for (final (row, id) in order.indexed) {
      next[(id, 'row')] = row.toDouble();
      next[(id, 'on')] = widget.lit.isEmpty || widget.lit.contains(id)
          ? 1
          : .34;
      next[(id, 'big')] = id == widget.focus && !widget.ring ? 1 : 0;
      next[(id, 'named')] = widget.blanks.contains(id) ? 0 : 1;
      if (before.contains(id)) continue;
      final carried = scope.carried == id;
      entering[(id, 'on')] = carried ? 1 : 0;
      if (carried) continue;
      waits[(id, 'on')] = math.min(.5, .12 + fresh * .12);
      fresh++;
    }
    for (final link in widget.links) {
      final near =
          widget.ring || link.from == widget.focus || link.to == widget.focus;
      next[tieKey(link)] = 1;
      entering[tieKey(link)] = 0;
      next[(tieKey(link), 'near')] = near ? 1 : 0;
      if (glide.goal(tieKey(link)) != 0) continue;
      waits[tieKey(link)] = math.max(
        waits[(link.from, 'on')] ?? 0,
        waits[(link.to, 'on')] ?? 0,
      );
    }
    glide.move(
      next,
      entering: entering,
      waits: waits,
      still: scope.still,
      time: Duration(milliseconds: fresh > 0 ? 1300 : 950),
    );
  }

  @override
  Widget build(BuildContext context) {
    final scope = StageScope.of(context);
    final large = MediaQuery.textScalerOf(context).scale(1) > 1.3;
    return LayoutBuilder(
      builder: (context, box) {
        final top = widget.title == null ? 0.0 : 64.0;
        final count = math.max(1, order.length);
        final tall = math.min(
          large ? 150.0 : 118.0,
          (box.maxHeight - top) / (count + .1),
        );
        return AnimatedBuilder(
          animation: glide.clock,
          builder: (context, _) => Stack(
            fit: StackFit.expand,
            clipBehavior: Clip.none,
            children: [
              if (widget.title case final title?)
                Positioned(
                  left: StageLook.margin,
                  right: StageLook.margin,
                  top: 0,
                  child: Text(title, style: scope.look.title()),
                ),
              RepaintBoundary(
                child: CustomPaint(
                  painter: TiesPainter(
                    links: widget.links,
                    glide: glide,
                    look: scope.look,
                    top: top,
                    tall: tall,
                    ring: widget.ring,
                  ),
                ),
              ),
              for (final node in widget.nodes)
                Positioned(
                  key: ValueKey(node.id),
                  left: TiesPainter.gutter,
                  right: StageLook.margin,
                  top: top + glide.of((node.id, 'row')) * tall,
                  height: tall,
                  child: TieRow(
                    node: node,
                    label: widget.ring || node.id == widget.focus
                        ? node.detail
                        : tieLabel(widget.links, widget.focus ?? '', node.id),
                    focused: !widget.ring && node.id == widget.focus,
                    on: glide.of((node.id, 'on')),
                    named: glide.of((node.id, 'named')),
                    big: glide.of((node.id, 'big')),
                    touched: () {
                      Haptics.select();
                      scope.touch(
                        node.id,
                        null,
                        widget.ring
                            ? StageCopy.what(node.name)
                            : StageCopy.who(node.name),
                      );
                    },
                  ),
                ),
            ],
          ),
        );
      },
    );
  }
}
