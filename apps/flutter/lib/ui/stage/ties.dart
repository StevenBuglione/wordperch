import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../domain/ties.dart';
import '../haptics.dart';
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
    this.told,
    this.title,
    super.key,
  });
  final List<TieNode> nodes;
  final List<TieLink> links;
  final String? focus, title, told;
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
  String? open;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (started) return;
    started = true;
    open = widget.told;
    _aim();
  }

  @override
  void didUpdateWidget(TiesPicture old) {
    super.didUpdateWidget(old);
    if (old.told != widget.told || old.focus != widget.focus) {
      open = widget.told;
    }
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
          : .56;
      next[(id, 'told')] = id == open ? 1 : 0;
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
      final near = widget.lit.isEmpty
          ? widget.ring || link.from == widget.focus || link.to == widget.focus
          : widget.lit.contains(link.from) && widget.lit.contains(link.to);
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

  void _touch(TieNode node, StageScope scope) {
    Haptics.select();
    setState(
      () => open = open == node.id || node.line.isEmpty ? null : node.id,
    );
    _aim();
    scope.touch(
      node.id,
      null,
      widget.ring ? scope.copy.what(node.name) : scope.copy.who(node.name),
    );
  }

  double _line(TieNode node, double wide, TextScaler scaler, StageLook look) {
    if (node.line.isEmpty) return 0;
    final painter = TextPainter(
      text: TextSpan(text: '“${node.line}”', style: look.kept()),
      textDirection: TextDirection.ltr,
      textScaler: scaler,
    )..layout(maxWidth: wide);
    final tall = painter.height + 18;
    painter.dispose();
    return tall;
  }

  @override
  Widget build(BuildContext context) {
    final scope = StageScope.of(context);
    final scaler = MediaQuery.textScalerOf(context);
    return LayoutBuilder(
      builder: (context, box) {
        final wide = box.maxWidth - TiesPainter.gutter - StageLook.margin;
        final lines = {
          for (final node in widget.nodes)
            node.id: _line(node, wide, scaler, scope.look),
        };
        return AnimatedBuilder(
          animation: glide.clock,
          builder: (context, _) {
            final extra = {
              for (final MapEntry(:key, :value) in lines.entries)
                key: value * glide.of((key, 'told')),
            };
            final more = extra.values.fold(0.0, (sum, one) => sum + one);
            final top = widget.title == null ? 0.0 : scaler.scale(32) + 32;
            final count = math.max(1, order.length);
            final least = scaler.scale(62) + 18;
            final tall = math.max(
              least,
              math.min(168.0, (box.maxHeight - top - more) / count),
            );
            final rows = (top: top, tall: tall, extra: extra);
            final whole = math.max(box.maxHeight, top + tall * count + more);
            final picture = SizedBox(
              height: whole,
              child: Stack(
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
                        rows: rows,
                      ),
                    ),
                  ),
                  for (final node in widget.nodes)
                    Positioned(
                      key: ValueKey(node.id),
                      left: TiesPainter.gutter,
                      right: StageLook.margin,
                      top: tieTop(glide, rows, node.id),
                      height: tall + extra[node.id]!,
                      child: TieRow(
                        node: node,
                        label: widget.ring || node.id == widget.focus
                            ? node.detail
                            : tieLabel(
                                widget.links,
                                widget.focus ?? '',
                                node.id,
                              ),
                        focused: !widget.ring && node.id == widget.focus,
                        on: glide.of((node.id, 'on')),
                        named: glide.of((node.id, 'named')),
                        big: glide.of((node.id, 'big')),
                        told: glide.of((node.id, 'told')),
                        touched: () => _touch(node, scope),
                      ),
                    ),
                ],
              ),
            );
            return whole <= box.maxHeight + 1
                ? picture
                : SingleChildScrollView(child: picture);
          },
        );
      },
    );
  }
}
