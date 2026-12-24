import 'package:flutter/semantics.dart';
import 'package:material_ui/material_ui.dart';

import '../../../domain/notebook_visuals/book_map.dart';
import '../../../domain/notebook_visuals/map_layout.dart';
import '../../../domain/notebook_visuals/spring.dart';
import '../../../domain/notebook_visuals/told.dart';
import '../../haptics.dart';
import '../../press.dart';
import 'copy.dart';
import 'look.dart';
import 'map_paint.dart';
import 'springs.dart';

class MapFrame {
  MapFrame({
    required this.map,
    required this.look,
    required this.width,
    required this.scaler,
    required this.direction,
  }) {
    final scale = scaler.scale(14) / 14;
    words = WordsKept(look, scaler, 150 * scale + 18, direction);
    final measured = <String, TextPainter>{};
    layout = MapLayout.of(
      map,
      width: width,
      scale: scale,
      name: (thing, widest) {
        final painter = measured[thing.id] = _name(thing.name, widest);
        return (width: painter.width, height: painter.height);
      },
      label: (tie, widest) {
        var wide = 0.0, high = 0.0;
        for (final moment in tie.moments) {
          if (moment.words.isEmpty) continue;
          final box = words.box(moment.words);
          if (box.width > wide) wide = box.width;
          if (box.height > high) high = box.height;
        }
        return (width: wide, height: high);
      },
    );
    names = [for (final placed in layout.things) measured[placed.thing.id]!];
    final kinds = {for (final thing in map.things) thing.kind};
    final steps = map.steps;
    colors = [
      for (final placed in layout.things)
        orbOf(
          placed.thing,
          steps[placed.thing.id]!,
          mixed: kinds.length > 1,
          look: look,
        ),
    ];
    initials = [
      for (final (i, placed) in layout.things.indexed)
        TextPainter(
          text: TextSpan(
            text: initialOf(placed.thing.name),
            style: look
                .spoken(
                  placed.radius * .92,
                  color: contrastOf(colors[i], Colors.white) >= 2.7
                      ? Colors.white
                      : const Color(0xff101313),
                )
                .copyWith(height: 1),
          ),
          textDirection: direction,
        )..layout(),
    ];
    order = {
      for (final (i, thing) in ([
        ...map.things,
      ]..sort((a, b) => steps[a.id]!.compareTo(steps[b.id]!))).indexed)
        thing.id: i,
    };
  }

  final BookMap map;
  final NotebookLook look;
  final double width;
  final TextScaler scaler;
  final TextDirection direction;
  late final WordsKept words;
  late final MapLayout layout;
  late final List<TextPainter> names, initials;
  late final List<Color> colors;
  late final Map<String, int> order;

  TextPainter _name(String name, double widest) {
    for (final size in const [14.0, 13.0, 12.0]) {
      final painter = TextPainter(
        text: TextSpan(
          text: name,
          style: look.strong.copyWith(fontSize: size, height: 1.2),
        ),
        textAlign: TextAlign.center,
        textDirection: direction,
        textScaler: scaler,
        maxLines: 2,
        ellipsis: '…',
      )..layout(maxWidth: widest);
      final last = size == 12;
      if (last || !painter.didExceedMaxLines && !_split(painter, name)) {
        return painter;
      }
      painter.dispose();
    }
    throw StateError('unreachable');
  }

  bool _split(TextPainter painter, String name) {
    final end = painter.getLineBoundary(const TextPosition(offset: 0)).end;
    if (end >= name.length) return false;
    return name[end - 1] != ' ' && name[end] != ' ' && name[end - 1] != '-';
  }

  bool matches(
    BookMap map,
    NotebookLook look,
    double width,
    TextScaler scaler,
    TextDirection direction,
  ) =>
      identical(map, this.map) &&
      look == this.look &&
      width == this.width &&
      scaler == this.scaler &&
      direction == this.direction;

  Set<MapTie> get unlabelled => {
    for (final placed in layout.ties)
      if (placed.label == null ||
          placed.tie.moments.any((moment) => words.cut(moment.words)))
        placed.tie,
  };

  void dispose() {
    words.dispose();
    for (final painter in [...names, ...initials]) {
      painter.dispose();
    }
  }
}

class MapCanvas extends StatefulWidget {
  const MapCanvas({
    required this.frame,
    required this.chapter,
    required this.chosen,
    required this.choose,
    required this.copy,
    super.key,
  });
  final MapFrame frame;
  final int chapter;
  final String? chosen;
  final ValueChanged<String> choose;
  final NotebookCopy copy;

  @override
  State<MapCanvas> createState() => _MapCanvasState();
}

class _MapCanvasState extends State<MapCanvas>
    with SingleTickerProviderStateMixin {
  late final clock = SpringClock(this);
  late List<Spring> seen, gone, rings;
  late List<TieMotion> ties;
  final kept = <int, ({String told, bool here, bool chosen, Widget child})>{};
  bool ready = false;

  MapFrame get frame => widget.frame;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    clock.still = MediaQuery.disableAnimationsOf(context);
    if (ready) return;
    ready = true;
    _load();
    _aim();
    if (clock.still) return;
    for (final (i, placed) in frame.layout.things.indexed) {
      seen[i].wait = frame.order[placed.thing.id]! * .035;
    }
    for (final tie in ties) {
      tie.line.wait = .22;
      tie.label.wait = .38;
    }
  }

  @override
  void didUpdateWidget(MapCanvas old) {
    super.didUpdateWidget(old);
    final fresh = old.frame != widget.frame;
    if (fresh) _load();
    if (fresh || old.chapter != widget.chapter || old.chosen != widget.chosen) {
      _aim(moved: old.chapter != widget.chapter, settle: fresh);
    }
  }

  void _load() {
    clock.clear();
    kept.clear();
    final count = frame.layout.things.length;
    seen = List.generate(count, (_) => clock.add(0, pace: 15, damping: .74));
    gone = List.generate(count, (_) => clock.add(0, pace: 8));
    rings = List.generate(count, (_) => clock.add(0, pace: 16));
    ties = [for (final placed in frame.layout.ties) TieMotion(placed, clock)];
  }

  void _aim({bool moved = false, bool settle = false}) {
    final map = frame.map, chapter = widget.chapter, chosen = widget.chosen;
    for (final (i, placed) in frame.layout.things.indexed) {
      final moment = placed.thing.at(chapter);
      seen[i].goal = moment == null ? 0 : 1;
      gone[i].goal = moment?.gone == true ? 1 : 0;
      rings[i].goal = moment != null && placed.thing.id == chosen ? 1 : 0;
    }
    final now = {
      for (final tie in ties)
        tie.placed.tie: ?map.tieAt(tie.placed.tie, chapter),
    };
    final fresh = {
      for (final MapEntry(key: tie, value: moment) in now.entries)
        if (moment.chapter == chapter && map.changes) tie,
    };
    final named = frame.layout.labelled(chosen, now.keys.toSet(), fresh);
    for (final tie in ties) {
      final moment = now[tie.placed.tie];
      final own = chosen != null && tie.placed.tie.touches(chosen);
      tie.line.goal = moment == null ? 0 : 1;
      tie.focus.goal = own || !frame.layout.busy ? 1 : 0;
      tie.label.goal = named.contains(tie.placed.tie) ? 1 : 0;
      tie.hot.goal = moved && fresh.contains(tie.placed.tie) ? 1 : 0;
      if (moment == null || moment.words == tie.words) continue;
      tie.was = tie.label.value < .05 ? '' : tie.words;
      tie.words = moment.words;
      tie.turn
        ..rest(0)
        ..goal = 1;
    }
    if (settle) {
      for (final spring in clock.springs) {
        spring.rest();
      }
    }
    clock.wake();
  }

  @override
  void dispose() {
    clock.dispose();
    super.dispose();
  }

  String _told(MapThing thing) => told([
    thing.name,
    ?thing.at(widget.chapter)?.words,
    for (final tie in frame.map.tiesOf(thing.id, widget.chapter))
      widget.copy.relation(tie.words, tie.other.name),
  ]);

  @override
  Widget build(BuildContext context) {
    final layout = frame.layout, look = frame.look;
    return Semantics(
      container: true,
      explicitChildNodes: true,
      label: widget.copy.openMap,
      child: SizedBox(
        width: layout.width,
        height: layout.height,
        child: Stack(
          fit: StackFit.expand,
          clipBehavior: Clip.none,
          children: [
            RepaintBoundary(
              child: CustomPaint(painter: TiesPainter(ties, look, clock)),
            ),
            Flow(
              clipBehavior: Clip.none,
              delegate: _Placed(layout.things, seen, gone, clock),
              children: [
                for (final (i, placed) in layout.things.indexed)
                  _thing(i, placed),
              ],
            ),
            IgnorePointer(
              child: RepaintBoundary(
                child: CustomPaint(
                  painter: LabelsPainter(
                    ties: ties,
                    rings: rings,
                    things: layout.things,
                    words: frame.words,
                    look: look,
                    clock: clock,
                  ),
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }

  Widget _thing(int i, PlacedThing placed) {
    final id = placed.thing.id;
    final here = placed.thing.at(widget.chapter) != null;
    final spoken = _told(placed.thing), chosen = id == widget.chosen;
    final before = kept[i];
    if (before != null &&
        before.told == spoken &&
        before.here == here &&
        before.chosen == chosen) {
      return before.child;
    }
    final wide = placed.name.width > placed.radius * 2
        ? placed.name.width
        : placed.radius * 2;
    final child = ExcludeSemantics(
      excluding: !here,
      child: IgnorePointer(
        ignoring: !here,
        child: ExcludeFocus(
          excluding: !here,
          child: Semantics(
            selected: chosen,
            sortKey: OrdinalSortKey(frame.order[id]!.toDouble()),
            child: Press(
              spoken,
              () {
                Haptics.selection();
                widget.choose(id);
              },
              CustomPaint(
                size: Size(
                  wide,
                  placed.name.bottom - placed.center.y + placed.radius,
                ),
                painter: ThingPainter(
                  color: frame.colors[i],
                  radius: placed.radius,
                  name: frame.names[i],
                  initial: frame.initials[i],
                  look: frame.look,
                ),
              ),
              radius: 18,
              grow: false,
              pointerFeedback: false,
            ),
          ),
        ),
      ),
    );
    kept[i] = (told: spoken, here: here, chosen: chosen, child: child);
    return child;
  }
}

class _Placed extends FlowDelegate {
  _Placed(this.things, this.seen, this.gone, SpringClock clock)
    : super(repaint: clock);
  final List<PlacedThing> things;
  final List<Spring> seen, gone;

  @override
  BoxConstraints getConstraintsForChild(int i, BoxConstraints constraints) =>
      const BoxConstraints();

  @override
  void paintChildren(FlowPaintingContext context) {
    for (final (i, placed) in things.indexed) {
      final shown = seen[i].value;
      if (shown < .01) continue;
      final size = context.getChildSize(i)!;
      final scale = .3 + .7 * shown;
      final x = placed.center.x, y = placed.center.y;
      context.paintChild(
        i,
        transform: Matrix4.translationValues(x, y, 0)
          ..scaleByDouble(scale, scale, 1, 1)
          ..translateByDouble(-size.width / 2, -placed.radius, 0, 1),
        opacity: (shown * (1 - .56 * gone[i].value)).clamp(0.0, 1.0),
      );
    }
  }

  @override
  bool shouldRepaint(_Placed old) => old.seen != seen || old.things != things;

  @override
  bool shouldRelayout(_Placed old) => old.things != things;
}
