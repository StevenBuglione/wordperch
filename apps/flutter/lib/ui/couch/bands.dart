import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

import 'follow.dart';

abstract interface class CouchLane {
  double? get place;
  bool enter();
}

class CouchBands extends StatefulWidget {
  const CouchBands({required this.child, super.key});
  final Widget child;

  static CouchBandsState? of(BuildContext context) =>
      context.getInheritedWidgetOfExactType<_BandsScope>()?.state;

  @override
  State<CouchBands> createState() => CouchBandsState();
}

class CouchBandsState extends State<CouchBands> {
  final _lanes = <CouchLane>{};
  final _places = <Object, int>{};

  void add(CouchLane lane) => _lanes.add(lane);
  void remove(CouchLane lane) => _lanes.remove(lane);

  bool knows(Object shelf) => _places.containsKey(shelf);
  int placeOf(Object shelf) => _places[shelf] ?? 0;
  void remember(Object shelf, int index) => _places[shelf] = index;

  bool step(CouchLane from, {required bool down}) {
    final here = from.place;
    if (here == null) return false;
    final ahead = [
      for (final lane in _lanes)
        if (lane != from)
          if (lane.place case final place?)
            if (down ? place > here + 1 : place < here - 1) (place, lane),
    ]..sort((a, b) => down ? a.$1.compareTo(b.$1) : b.$1.compareTo(a.$1));
    for (final (_, lane) in ahead) {
      if (lane.enter()) return true;
    }
    return false;
  }

  @override
  Widget build(BuildContext context) => _BandsScope(this, child: widget.child);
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

  static bool holds(BuildContext context) =>
      context.getInheritedWidgetOfExactType<_BandScope>() != null;

  @override
  State<CouchBand> createState() => _CouchBandState();
}

class _CouchBandState extends State<CouchBand> implements CouchLane {
  final _group = FocusNode(
    debugLabel: 'Band',
    canRequestFocus: false,
    skipTraversal: true,
  );
  CouchBandsState? _bands;
  FocusNode? _last;
  bool _inside = false;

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
    super.dispose();
  }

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

  @override
  bool enter() {
    final open = _open;
    if (open.isEmpty) return false;
    (open.contains(_last) ? _last! : open.first).requestFocus();
    return true;
  }

  KeyEventResult _key(FocusNode _, KeyEvent event) {
    if (!CouchKeys.moves(event)) return KeyEventResult.ignored;
    final key = event.logicalKey;
    if (CouchKeys.sideways(key)) {
      final open = _open;
      final at = open.indexWhere((node) => node.hasPrimaryFocus);
      if (at < 0) return KeyEventResult.ignored;
      final next = at + (key == LogicalKeyboardKey.arrowRight ? 1 : -1);
      if (next < 0 || next >= open.length) {
        _last = open[at];
        return CouchEdge.of(context) == key
            ? KeyEventResult.ignored
            : KeyEventResult.handled;
      }
      open[next].requestFocus();
      return KeyEventResult.handled;
    }
    if (!CouchKeys.upright(key)) return KeyEventResult.ignored;
    _last = FocusManager.instance.primaryFocus;
    final moved =
        _bands?.step(this, down: key == LogicalKeyboardKey.arrowDown) ?? false;
    return moved ? KeyEventResult.handled : KeyEventResult.ignored;
  }

  void _changed(bool inside) {
    if (inside && !_inside) _reveal();
    _inside = inside;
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
  const _BandScope({required super.child});

  @override
  bool updateShouldNotify(_BandScope old) => false;
}

class CouchEdge extends InheritedWidget {
  const CouchEdge(this.open, {required super.child, super.key});
  final LogicalKeyboardKey open;

  static LogicalKeyboardKey? of(BuildContext context) =>
      context.getInheritedWidgetOfExactType<CouchEdge>()?.open;

  @override
  bool updateShouldNotify(CouchEdge old) => old.open != open;
}
