import 'dart:math' as math;

import 'package:flutter/foundation.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

import 'follow.dart';

abstract interface class CouchLane {
  double? get place;
  double? get across;
  bool enter({double? across, bool down = true});
}

class CouchBands extends StatefulWidget {
  const CouchBands({required this.child, super.key});
  final Widget child;

  static CouchBandsState? of(BuildContext context) =>
      context.getInheritedWidgetOfExactType<_BandsScope>()?.state;

  static double lineOf(RenderBox box) =>
      box.localToGlobal(Offset(math.min(box.size.width / 2, 100), 0)).dx;

  @override
  State<CouchBands> createState() => CouchBandsState();
}

class CouchBandsState extends State<CouchBands> {
  final _lanes = <CouchLane>{};
  final _places = <Object, int>{};
  (CouchLane, double)? _line;

  void add(CouchLane lane) => _lanes.add(lane);
  void remove(CouchLane lane) => _lanes.remove(lane);

  bool knows(Object shelf) => _places.containsKey(shelf);
  int placeOf(Object shelf) => _places[shelf] ?? 0;
  void remember(Object shelf, int index) => _places[shelf] = index;

  void turned() => _line = null;

  bool step(CouchLane from, {required bool down}) {
    final here = from.place;
    if (here == null) return false;
    final across = switch (_line) {
      (final lane, final line) when lane == from => line,
      _ => from.across,
    };
    final ahead = [
      for (final lane in _lanes)
        if (lane != from)
          if (lane.place case final place?)
            if (down ? place > here + 1 : place < here - 1) (place, lane),
    ]..sort((a, b) => down ? a.$1.compareTo(b.$1) : b.$1.compareTo(a.$1));
    for (final (_, lane) in ahead) {
      if (lane.enter(across: across, down: down)) {
        _line = across == null ? null : (lane, across);
        return true;
      }
    }
    return false;
  }

  KeyEventResult _stop(FocusNode _, KeyEvent event) {
    if (CouchKeys.moves(event) &&
        CouchKeys.upright(event.logicalKey) &&
        !CouchOutside.of(context)) {
      return KeyEventResult.handled;
    }
    return KeyEventResult.ignored;
  }

  @override
  Widget build(BuildContext context) => _BandsScope(
    this,
    child: Focus(
      canRequestFocus: false,
      skipTraversal: true,
      includeSemantics: false,
      onKeyEvent: _stop,
      child: widget.child,
    ),
  );
}

class CouchOutside extends InheritedWidget {
  const CouchOutside({required super.child, super.key});

  static bool of(BuildContext context) =>
      context.getInheritedWidgetOfExactType<CouchOutside>() != null;

  @override
  bool updateShouldNotify(CouchOutside old) => false;
}

class _BandsScope extends InheritedWidget {
  const _BandsScope(this.state, {required super.child});
  final CouchBandsState state;

  @override
  bool updateShouldNotify(_BandsScope old) => old.state != state;
}

abstract final class CouchKeys {
  static bool moves(KeyEvent event) =>
      event is KeyDownEvent || event is KeyRepeatEvent;

  static bool sideways(LogicalKeyboardKey key) =>
      key == LogicalKeyboardKey.arrowLeft ||
      key == LogicalKeyboardKey.arrowRight;

  static bool upright(LogicalKeyboardKey key) =>
      key == LogicalKeyboardKey.arrowUp || key == LogicalKeyboardKey.arrowDown;
}

class CouchBand extends StatefulWidget {
  const CouchBand({required this.child, this.room = roomAbove, super.key});
  final Widget child;
  final double room;

  static const roomAbove = 118.0;

  static double roomBelow(BuildContext context) =>
      MediaQuery.paddingOf(context).bottom + 22;

  static CouchBandState? of(BuildContext context) =>
      context.getInheritedWidgetOfExactType<_BandScope>()?.state;

  @override
  State<CouchBand> createState() => CouchBandState();
}

class CouchBandState extends State<CouchBand> implements CouchLane {
  final _group = FocusNode(
    debugLabel: 'Band',
    canRequestFocus: false,
    skipTraversal: true,
  );
  final _rows = <FocusNode, CouchLane>{};
  CouchBandsState? _bands;
  FocusNode? _last;
  bool _inside = false;
  final _lit = ValueNotifier(false);
  ValueListenable<bool> get lit => _lit;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _bands?.remove(this);
    _bands = CouchBands.of(context)?..add(this);
  }

  @override
  void dispose() {
    _bands?.remove(this);
    _group.dispose();
    _lit.dispose();
    super.dispose();
  }

  void hold(FocusNode node, CouchLane row) => _rows[node] = row;
  void release(FocusNode node) => _rows.remove(node);

  RenderBox? get _box {
    if (!mounted) return null;
    final box = context.findRenderObject();
    return box is RenderBox && box.attached && box.hasSize ? box : null;
  }

  @override
  double? get place => switch (_box) {
    null => null,
    final box => switch (RenderAbstractViewport.maybeOf(box)) {
      null => box.localToGlobal(Offset.zero).dy,
      final view => view.getOffsetToReveal(box, 0).offset,
    },
  };

  List<FocusNode> get _open => [
    for (final node in _group.traversalDescendants)
      if (node.canRequestFocus && node.context != null) node,
  ]..sort((a, b) => a.rect.center.dx.compareTo(b.rect.center.dx));

  static List<FocusNode> _rowOf(FocusNode one, List<FocusNode> all) {
    final middle = one.rect.center.dy;
    return [
      for (final node in all)
        if (node.rect.top <= middle && middle <= node.rect.bottom) node,
    ];
  }

  static List<FocusNode> _nextRow(
    FocusNode from,
    List<FocusNode> all, {
    required bool down,
  }) {
    final row = _rowOf(from, all);
    final beyond = [
      for (final node in all)
        if (!row.contains(node) &&
            (node.rect.center.dy > from.rect.center.dy) == down)
          node,
    ];
    if (beyond.isEmpty) return const [];
    final close = beyond.reduce(
      (a, b) => (a.rect.center.dy < b.rect.center.dy) == down ? a : b,
    );
    return _rowOf(close, beyond);
  }

  static FocusNode _under(double across, List<FocusNode> row) =>
      row.reduce((a, b) => _off(b, across) < _off(a, across) ? b : a);

  static double _off(FocusNode node, double across) {
    final rect = node.rect;
    return across < rect.left
        ? rect.left - across
        : across > rect.right
        ? across - rect.right
        : 0;
  }

  @override
  double? get across {
    final node = _open.where((node) => node.hasPrimaryFocus).firstOrNull;
    return _rows[node]?.across ??
        switch (node?.context?.findRenderObject()) {
          final RenderBox box when box.hasSize => CouchBands.lineOf(box),
          _ => null,
        };
  }

  @override
  bool enter({double? across, bool down = true}) {
    final all = _open;
    if (all.isEmpty) return false;
    final edge = all.reduce(
      (a, b) => (a.rect.center.dy <= b.rect.center.dy) == down ? a : b,
    );
    final open = across == null ? all : _rowOf(edge, all);
    final next = across == null
        ? open.contains(_last)
              ? _last!
              : open.first
        : _under(across, open);
    if (_rows[next] case final row?) {
      return row.enter(across: across, down: down);
    }
    next.requestFocus();
    return true;
  }

  KeyEventResult _key(FocusNode _, KeyEvent event) {
    if (!CouchKeys.moves(event)) return KeyEventResult.ignored;
    final key = event.logicalKey;
    if (CouchKeys.sideways(key)) {
      final all = _open;
      final here = all.where((node) => node.hasPrimaryFocus).firstOrNull;
      if (here == null) return KeyEventResult.ignored;
      final open = _rowOf(here, all);
      final at = open.indexOf(here);
      final next = at + (key == LogicalKeyboardKey.arrowRight ? 1 : -1);
      if (next < 0 || next >= open.length) {
        _last = open[at];
        if (CouchEdge.opens(context, key)) return KeyEventResult.ignored;
        return KeyEventResult.handled;
      }
      _bands?.turned();
      open[next].requestFocus();
      return KeyEventResult.handled;
    }
    if (!CouchKeys.upright(key)) return KeyEventResult.ignored;
    final down = key == LogicalKeyboardKey.arrowDown;
    final all = _open;
    final here = all.where((node) => node.hasPrimaryFocus).firstOrNull;
    if (here != null) {
      final row = _nextRow(here, all, down: down);
      if (row.isNotEmpty) {
        final next = _under(across ?? here.rect.center.dx, row);
        if (_rows[next] case final lane?) {
          lane.enter(across: across, down: down);
        } else {
          next.requestFocus();
        }
        return KeyEventResult.handled;
      }
    }
    _last = here;
    final moved = _bands?.step(this, down: down) ?? false;
    return moved ? KeyEventResult.handled : KeyEventResult.ignored;
  }

  void _changed(bool inside) {
    if (inside && !_inside) _reveal();
    _inside = inside;
    _lit.value = inside;
  }

  void _reveal() => WidgetsBinding.instance
    ..addPostFrameCallback((_) {
      if (!mounted || !_inside) return;
      final scroll = Scrollable.maybeOf(context, axis: Axis.vertical);
      final (at, box) = (place, _box);
      if (scroll == null || at == null || box == null) return;
      final position = scroll.position;
      final fits =
          at + box.size.height + CouchBand.roomBelow(context) <=
          position.viewportDimension;
      Follow.to(scroll.context, position, fits ? 0 : at - widget.room);
    })
    ..ensureVisualUpdate();

  @override
  Widget build(BuildContext context) => _BandScope(
    this,
    child: Focus(
      focusNode: _group,
      includeSemantics: false,
      onKeyEvent: _key,
      onFocusChange: _changed,
      child: widget.child,
    ),
  );
}

class _BandScope extends InheritedWidget {
  const _BandScope(this.state, {required super.child});
  final CouchBandState state;

  @override
  bool updateShouldNotify(_BandScope old) => false;
}

class CouchEdge extends InheritedWidget {
  const CouchEdge(this.open, {required super.child, this.also, super.key});
  final LogicalKeyboardKey open;
  final LogicalKeyboardKey? also;

  static bool opens(BuildContext context, LogicalKeyboardKey key) =>
      switch (context.getInheritedWidgetOfExactType<CouchEdge>()) {
        final edge? => edge.open == key || edge.also == key,
        null => false,
      };

  @override
  bool updateShouldNotify(CouchEdge old) =>
      old.open != open || old.also != also;
}
