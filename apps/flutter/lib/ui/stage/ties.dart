import 'dart:ui' show lerpDouble;

import 'package:flutter/foundation.dart';
import 'package:flutter/semantics.dart';
import 'package:material_ui/material_ui.dart';

import '../../domain/ties.dart';
import '../adaptive.dart';
import '../haptics.dart';
import 'keys.dart';
import 'look.dart';
import 'ties_layout.dart';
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
    with SingleTickerProviderStateMixin {
  late final change = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 1150),
  );
  TiesLayout? now, before;
  Map<String, TieSeat> from = const {};
  Set<String> hidden = const {}, was = const {};
  String? open;
  final seen = <(String, String)>[];
  bool started = false, fresh = true;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    now = null;
    if (started) return;
    started = true;
    hidden = was = widget.blanks;
    final scope = StageScope.of(context);
    if (scope.still || scope.settled) {
      change.value = 1;
    } else {
      change.forward().ignore();
    }
  }

  @override
  void didUpdateWidget(TiesPicture old) {
    super.didUpdateWidget(old);
    if (_alike(old, widget)) return;
    if (old.focus != widget.focus || !setEquals(old.lit, widget.lit)) {
      open = null;
    }
    _turn();
  }

  @override
  void dispose() {
    change.dispose();
    super.dispose();
  }

  static bool _alike(TiesPicture a, TiesPicture b) =>
      listEquals(a.nodes, b.nodes) &&
      listEquals(a.links, b.links) &&
      a.focus == b.focus &&
      a.title == b.title &&
      a.ring == b.ring &&
      setEquals(a.lit, b.lit) &&
      setEquals(a.blanks, b.blanks);

  void _turn() {
    final last = now;
    if (last == null) return;
    from = {for (final id in last.seats.keys) id: _seat(last, id)};
    was = hidden;
    hidden = widget.blanks;
    before = last;
    now = null;
    fresh = false;
    if (StageScope.of(context).still) {
      change.value = 1;
    } else {
      change.forward(from: 0).ignore();
    }
  }

  TieSeat _seat(TiesLayout layout, String id) {
    final to = layout.seats[id]!;
    final start = from[id];
    if (start == null) return to;
    final t = StageLook.settle.transform(change.value);
    return (
      box: Rect.lerp(start.box, to.box, t)!,
      size: lerpDouble(start.size, to.size, t)!,
      color: Color.lerp(start.color, to.color, t)!,
    );
  }

  void _touch(TieNode node, StageScope scope) {
    Haptics.press();
    if (node.line.isNotEmpty) {
      open = open == node.id ? null : node.id;
      setState(_turn);
    }
    if (!scope.asks) return;
    scope.touch(node.id, null, _question(node, scope));
  }

  String _question(TieNode node, StageScope scope) => hidden.contains(node.id)
      ? scope.copy.missing
      : widget.ring
      ? scope.copy.what(node.name)
      : scope.copy.who(node.name);

  void _remember(TieScene scene) {
    final head = scene.head;
    if (head == null || widget.lit.isEmpty) return;
    for (final id in scene.beside) {
      if (!seen.contains((head, id)) && !seen.contains((id, head))) {
        seen.add((head, id));
      }
    }
  }

  double _past(double start, double end) =>
      Interval(start, end, curve: Curves.easeOut).transform(change.value);

  @override
  Widget build(BuildContext context) => MediaQuery.withClampedTextScaling(
    maxScaleFactor: StageLook.largest,
    child: Builder(builder: _laid),
  );

  Widget _laid(BuildContext context) {
    final scope = StageScope.of(context);
    final scaler = MediaQuery.textScalerOf(context);
    return LayoutBuilder(
      builder: (context, box) {
        final size = box.biggest;
        final layout = now?.size == size
            ? now!
            : now = TiesLayout(
                phone: displayOf(context).mobile,
                size: size,
                scene: tieScene(
                  widget.nodes,
                  widget.links,
                  widget.focus,
                  lit: widget.lit,
                  open: open,
                  ring: widget.ring,
                  seen: seen,
                ),
                nodes: widget.nodes,
                links: widget.links,
                open: open,
                title: widget.title,
                ring: widget.ring,
                look: scope.look,
                scaler: scaler,
                language: Localizations.localeOf(context).languageCode,
              );
        _remember(layout.scene);
        for (final node in widget.nodes) {
          final seat = layout.seats[node.id];
          if (seat == null) continue;
          scope.anchors.put(node.id, (
            box: seat.box,
            text: node.name,
            style: scope.look.title(seat.color, seat.size),
            wide: double.infinity,
          ));
        }
        return AnimatedBuilder(
          animation: change,
          builder: (context, _) => _whole(scope, layout, scaler),
        );
      },
    );
  }

  Widget _whole(StageScope scope, TiesLayout layout, TextScaler scaler) {
    final t = StageLook.settle.transform(change.value);
    final scene = layout.scene, last = before?.scene;
    final order = [?scene.head, ...scene.beside, ...scene.resting];
    final rank = {for (final (i, id) in order.indexed) id: i};
    double shown(String id) {
      if (from.containsKey(id) || scope.carried == id) return 1;
      final late = fresh ? (rank[id]! * .1).clamp(0, .4).toDouble() : .2;
      return _past(late, late + .45);
    }

    return Stack(
      fit: StackFit.expand,
      clipBehavior: Clip.none,
      children: [
        RepaintBoundary(
          child: CustomPaint(
            painter: TiesPainter(
              threads: _threads(layout),
              look: scope.look,
              starts: lerpDouble(
                before?.starts ?? layout.starts,
                layout.starts,
                t,
              )!,
              rests: layout.rests,
              resting:
                  scene.resting.isEmpty || scene.beside.isEmpty || widget.ring
                  ? 0
                  : last == null || last.resting.isEmpty || last.beside.isEmpty
                  ? _past(.5, 1)
                  : 1,
            ),
          ),
        ),
        for (final phrase in before?.phrases ?? const <TiePhrase>[])
          if (_twin(phrase, layout) == null)
            _phrase(
              phrase,
              _beside(phrase, before!, layout),
              1 - _past(0, .22),
              leaving: true,
            ),
        for (final phrase in layout.phrases)
          if (_twin(phrase, before) case final old?)
            _phrase(phrase, Rect.lerp(old.box, phrase.box, t)!, 1)
          else
            _phrase(
              phrase,
              _beside(phrase, layout, layout).translate(
                0,
                (_above(phrase, layout) ? -8 : 12) * (1 - _past(.34, .9)),
              ),
              _past(.34, .82),
            ),
        for (final node in widget.nodes)
          if (layout.seats.containsKey(node.id))
            _name(
              scope,
              node,
              _seat(layout, node.id),
              shown(node.id),
              rank[node.id]!,
              scaler,
              layout,
            ),
      ],
    );
  }

  List<TieThread> _threads(TiesLayout layout) {
    final scene = layout.scene, last = before?.scene;
    final all = <TieThread>[];
    void add(
      String a,
      String b,
      double grown,
      double alpha, {
      bool round = false,
    }) {
      final link = widget.links
          .where(
            (link) =>
                link.from == a && link.to == b ||
                link.to == a && link.from == b,
          )
          .firstOrNull;
      if (link == null || layout.seats[a] == null || layout.seats[b] == null) {
        return;
      }
      all.add((
        from: _seat(layout, a).box,
        to: _seat(layout, b).box,
        grown: grown,
        alpha: alpha,
        cause: link.cause,
        imagined: link.imagined,
        round: round,
      ));
    }

    List<(String, String, bool)> pairs(TieScene scene) {
      final head = scene.head;
      if (head == null || scene.beside.isEmpty) return const [];
      if (!widget.ring) {
        return [for (final id in scene.beside) (head, id, false)];
      }
      final round = [head, ...scene.beside];
      return [
        for (var i = 1; i < round.length; i++) (round[i - 1], round[i], false),
        if (round.length > 2) (round.last, head, true),
      ];
    }

    final wanted = pairs(scene);
    final old = last == null ? const <(String, String, bool)>[] : pairs(last);
    for (final (a, b, round) in old) {
      if (wanted.contains((a, b, round))) continue;
      add(a, b, 1, 1 - _past(0, .16), round: round);
    }
    for (final (i, (a, b, round)) in wanted.indexed) {
      final kept = old.contains((a, b, round));
      final late = .28 + (i * .1).clamp(0, .3);
      add(
        a,
        b,
        kept
            ? 1
            : Interval(
                late,
                1,
                curve: Curves.easeInOut,
              ).transform(change.value),
        scene.past.contains(b) ? .5 : 1,
        round: round,
      );
    }
    return all;
  }

  static bool _above(TiePhrase phrase, TiesLayout set) {
    final name = set.seats[phrase.of]?.box;
    return name != null && phrase.box.top < name.top;
  }

  Rect _beside(TiePhrase phrase, TiesLayout set, TiesLayout layout) {
    final home = set.seats[phrase.of]?.box;
    if (home == null || !layout.seats.containsKey(phrase.of)) return phrase.box;
    final name = _seat(layout, phrase.of).box;
    return phrase.box.translate(
      0,
      _above(phrase, set) ? name.top - home.top : name.bottom - home.bottom,
    );
  }

  static TiePhrase? _twin(TiePhrase phrase, TiesLayout? among) => among?.phrases
      .where(
        (other) =>
            other.of == phrase.of &&
            other.words == phrase.words &&
            other.style.fontSize == phrase.style.fontSize,
      )
      .firstOrNull;

  Widget _phrase(
    TiePhrase phrase,
    Rect box,
    double alpha, {
    bool leaving = false,
  }) => Positioned(
    left: box.left,
    top: box.top,
    width: box.width,
    child: IgnorePointer(
      child: ExcludeSemantics(
        excluding: !phrase.title || leaving,
        child: Opacity(
          opacity: alpha.clamp(0, 1),
          child: Text(phrase.words, style: phrase.style),
        ),
      ),
    ),
  );

  Widget _name(
    StageScope scope,
    TieNode node,
    TieSeat seat,
    double shown,
    int rank,
    TextScaler scaler,
    TiesLayout layout,
  ) {
    const base = 40.0;
    final veiled = hidden.contains(node.id);
    final waits = seat.box.top >= layout.rests - 1;
    final named = veiled
        ? 0.0
        : was.contains(node.id)
        ? _past(0, .5)
        : 1.0;
    final taken = scope.asks || node.line.isNotEmpty
        ? () => _touch(node, scope)
        : null;
    final reach = seat.box.height < 44 ? (44 - seat.box.height) / 2 : 0.0;
    return Positioned.fromRect(
      rect: seat.box.inflate(reach),
      child: Semantics(
        button: taken != null,
        sortKey: OrdinalSortKey(rank.toDouble()),
        label: [
          veiled ? scope.copy.unnamed : node.name,
          for (final phrase in layout.phrases)
            if (phrase.of == node.id) phrase.words,
        ].join('. '),
        hint: scope.asks ? _question(node, scope) : null,
        onTap: taken,
        child: StageKeys(
          press: taken,
          room: StageKeys.aroundName,
          child: ExcludeSemantics(
            child: GestureDetector(
              behavior: HitTestBehavior.opaque,
              onTap: taken,
              child: AnimatedOpacity(
                opacity: scope.hearing && waits ? 0 : 1,
                duration: Duration(milliseconds: scope.still ? 0 : 240),
                child: Padding(
                  padding: EdgeInsets.all(reach),
                  child: Stack(
                    clipBehavior: Clip.none,
                    children: [
                      if (named < 1)
                        Positioned(
                          left: 0,
                          right: 0,
                          bottom: seat.box.height * .2,
                          child: Opacity(
                            opacity: (1 - named) * shown,
                            child: SizedBox(
                              height: 2,
                              child: ColoredBox(color: scope.look.quiet),
                            ),
                          ),
                        ),
                      Positioned(
                        left: 0,
                        top: 0,
                        child: Transform.scale(
                          alignment: Alignment.topLeft,
                          scale: seat.size / base,
                          child: Opacity(
                            opacity: scope.carried == node.id
                                ? 0
                                : shown * named,
                            child: Text(
                              node.name,
                              softWrap: false,
                              style: scope.look.title(seat.color, base),
                            ),
                          ),
                        ),
                      ),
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
