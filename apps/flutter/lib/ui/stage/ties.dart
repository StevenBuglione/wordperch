import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

import '../../domain/ties_layout.dart';
import '../haptics.dart';
import 'copy.dart';
import 'glide.dart';
import 'look.dart';
import 'ties_painter.dart';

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
  final layout = TiesLayout();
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
    final before = {...layout.spots};
    layout.place(widget.nodes, widget.links, widget.focus, ring: widget.ring);
    final center = widget.ring
        ? const Spot(0, 0)
        : layout.spots[widget.focus] ?? const Spot(0, 0);
    final near = {
      for (final link in widget.links) ...{
        if (link.from == widget.focus) link.to,
        if (link.to == widget.focus) link.from,
      },
    };
    final next = <Object, double>{'x': center.x, 'y': center.y};
    final entering = <Object, double>{};
    final waits = <Object, double>{};
    var fresh = 0;
    for (final node in widget.nodes) {
      final at = layout.spots[node.id]!;
      final focused = node.id == widget.focus;
      next[(node.id, 'x')] = at.x;
      next[(node.id, 'y')] = at.y;
      next[(node.id, 'big')] = focused && !widget.ring ? 1 : 0;
      next[(node.id, 'on')] = widget.lit.isNotEmpty
          ? (widget.lit.contains(node.id) ? 1 : .34)
          : widget.ring || focused || near.contains(node.id)
          ? 1
          : .3;
      next[(node.id, 'named')] = widget.blanks.contains(node.id) ? 0 : 1;
      if (!before.containsKey(node.id)) {
        final carried = StageScope.of(context).carried == node.id;
        entering[(node.id, 'on')] = carried ? 1 : 0;
        if (carried) continue;
        final delay = math.min(.55, .1 + fresh * .13);
        waits[(node.id, 'on')] = delay;
        fresh++;
      }
    }
    for (final link in widget.links) {
      final key = tieKey(link);
      next[key] = 1;
      entering[key] = 0;
      final later = [
        waits[(link.from, 'on')] ?? 0,
        waits[(link.to, 'on')] ?? 0,
      ].fold(0.0, math.max);
      if (glide.goal(key) == 0) waits[key] = math.min(.6, later);
    }
    glide.move(
      next,
      entering: entering,
      waits: waits,
      still: StageScope.of(context).still,
      time: Duration(milliseconds: fresh > 0 ? 1400 : 900),
    );
  }

  @override
  Widget build(BuildContext context) {
    final scope = StageScope.of(context);
    final scaler = MediaQuery.textScalerOf(context).clamp(maxScaleFactor: 1.5);
    return LayoutBuilder(
      builder: (context, box) {
        final size = box.biggest;
        return AnimatedBuilder(
          animation: glide.clock,
          builder: (context, _) {
            final scene = TiesScene(
              nodes: widget.nodes,
              links: widget.links,
              glide: glide,
              look: scope.look,
              size: size,
              scaler: scaler,
              ring: widget.ring,
              top: widget.title == null ? 0 : 58,
              carried: scope.carried,
            );
            if (glide.clock.isCompleted || scope.carried != null) {
              scene.anchor(scope.anchors);
            }
            return Stack(
              fit: StackFit.expand,
              clipBehavior: Clip.none,
              children: [
                RepaintBoundary(
                  child: CustomPaint(painter: TiesPainter(scene)),
                ),
                if (widget.title case final title?)
                  Positioned(
                    top: 0,
                    left: StageLook.margin,
                    right: StageLook.margin,
                    child: Text(title, style: scope.look.title()),
                  ),
                for (final node in widget.nodes)
                  if (scene.frame(node.id) case final Rect frame)
                    Positioned.fromRect(
                      rect: Rect.fromCenter(
                        center: frame.center,
                        width: math.max(52, frame.width + 20),
                        height: math.max(48, frame.height + 14),
                      ),
                      child: Semantics(
                        button: true,
                        label: widget.blanks.contains(node.id)
                            ? ''
                            : '${node.name}. ${node.detail}',
                        child: GestureDetector(
                          behavior: HitTestBehavior.opaque,
                          onTap: () {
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
                    ),
              ],
            );
          },
        );
      },
    );
  }
}

(String, String, String) tieKey(TieLink link) => (link.from, link.to, 'link');

Offset ringPoint(ui.Offset center, double rx, double ry, double turn) =>
    center + Offset(math.cos(turn) * rx, math.sin(turn) * ry);
