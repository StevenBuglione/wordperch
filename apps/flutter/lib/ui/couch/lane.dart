import 'dart:math' as math;

import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import 'bands.dart';
import 'follow.dart';
import 'keeper.dart';
import 'key_pace.dart';
import 'press.dart';
import 'standing.dart';

typedef CouchCell = Widget Function(BuildContext context, int index);
typedef CouchHold = void Function(BuildContext cell, int index);

abstract class LaneState<T extends StatefulWidget> extends State<T>
    implements CouchLane {
  final node = FocusNode(debugLabel: 'Shelf');
  late final keys = OkKey(
    run: () => open(at),
    hold: () => switch (_cell) {
      final cell? when holds && cell.mounted => () => hold(cell, at),
      _ => null,
    },
  );
  CouchBandsState? bands;
  int at = 0;
  BuildContext? _cell;
  bool lit = false;
  CouchBandState? _band;
  final _turn = _Turn();
  final _steps = KeyPace();
  int repeats = 0;

  bool get nested => _band != null;
  int get count;
  Object get memory;
  bool get first;
  bool get holds;
  Object? idAt(T lane, int index) => null;
  void open(int index);
  void hold(BuildContext cell, int index);
  void moved(int from, {required bool quick});
  KeyEventResult arrow(LogicalKeyboardKey key, {required bool quick});

  @override
  void initState() {
    super.initState();
    node.addListener(_changed);
    if (first) FocusKeeper.want(node);
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (bands == null) {
      bands = CouchBands.of(context);
      _band = CouchBand.of(context)?..hold(node, this);
      if (!nested) bands?.add(this);
      at = math.max(0, math.min(bands?.placeOf(memory) ?? 0, count - 1));
    }
  }

  @override
  void didUpdateWidget(T oldWidget) {
    super.didUpdateWidget(oldWidget);
    final chosen = node.hasFocus || node.enclosingScope?.focusedChild == node;
    final id = chosen ? idAt(oldWidget, at) : null;
    if (at >= count) at = math.max(0, count - 1);
    if (id == null || idAt(widget, at) == id) return;
    final next = Iterable<int>.generate(
      count,
    ).where((i) => idAt(widget, i) == id).firstOrNull;
    if (next == null) return;
    at = next;
    shifted();
    bands?.remember(memory, next);
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) moved(next, quick: false);
    });
  }

  @override
  void dispose() {
    keys.cancel();
    _steps.dispose();
    _turn.dispose();
    bands?.remove(this);
    _band?.release(node);
    FocusKeeper.forget(node);
    node.dispose();
    super.dispose();
  }

  void turn(VoidCallback change) {
    change();
    _turn.now();
  }

  void _changed() {
    if (!mounted || node.hasPrimaryFocus == lit) return;
    turn(() => lit = node.hasPrimaryFocus);
    if (!lit) {
      keys.cancel();
      return left();
    }
    after(() => moved(at, quick: false));
  }

  void left() {}

  void shifted() {}

  void after(VoidCallback run) => WidgetsBinding.instance
    ..addPostFrameCallback((_) {
      if (mounted && lit) run();
    })
    ..ensureVisualUpdate();

  RenderBox? get _seat {
    final cell = _cell;
    if (cell == null || !cell.mounted) return null;
    final box = cell.findRenderObject();
    return box is RenderBox && box.attached && box.hasSize ? box : null;
  }

  @override
  double? get across => switch (_seat) {
    final box? => CouchBands.lineOf(box),
    null => null,
  };

  int nearest(double across, {required bool down});

  @override
  bool enter({double? across, bool down = true}) {
    if (count == 0) return false;
    if (across != null) {
      final next = nearest(across, down: down).clamp(0, count - 1);
      if (next != at) {
        turn(() => at = next);
        bands?.remember(memory, next);
      }
    }
    node.requestFocus();
    return true;
  }

  void go(int index, {required bool quick}) {
    final from = at;
    if (index == from) return;
    keys.cancel();
    turn(() => at = index);
    bands?.remember(memory, index);
    after(() => moved(from, quick: quick));
  }

  bool paced(KeyEvent event, int milliseconds) {
    if (event is KeyDownEvent) {
      repeats = 0;
      _steps.begin(milliseconds);
      return true;
    }
    if (!_steps.step(milliseconds)) return false;
    repeats++;
    return true;
  }

  int get pace;
  KeyEventResult page(LogicalKeyboardKey key, {required bool quick}) =>
      KeyEventResult.ignored;

  KeyEventResult key(FocusNode _, KeyEvent event) {
    if (keys.handle(event) == KeyEventResult.handled) {
      return KeyEventResult.handled;
    }
    final key = event.logicalKey;
    if (!CouchKeys.moves(event)) return KeyEventResult.ignored;
    if (!CouchKeys.sideways(key) && !CouchKeys.upright(key)) {
      return page(key, quick: event is KeyRepeatEvent);
    }
    if (!paced(event, pace)) return KeyEventResult.handled;
    return arrow(key, quick: event is KeyRepeatEvent);
  }

  KeyEventResult leave(LogicalKeyboardKey key) => switch (key) {
    LogicalKeyboardKey.arrowUp || LogicalKeyboardKey.arrowDown =>
      !nested &&
              (bands?.step(this, down: key == LogicalKeyboardKey.arrowDown) ??
                  false)
          ? KeyEventResult.handled
          : KeyEventResult.ignored,
    _ when CouchEdge.opens(context, key) => KeyEventResult.ignored,
    _ => KeyEventResult.handled,
  };

  Widget cell(int index, String name, WidgetBuilder child, {bool? chosen}) =>
      _LaneCell(this, index, name, child, chosen);

  Widget held(Widget child) => Focus(
    focusNode: node,
    autofocus: first,
    includeSemantics: false,
    onKeyEvent: key,
    child: child,
  );
}

class _Turn extends ChangeNotifier {
  void now() => notifyListeners();
}

class _LaneCell extends StatefulWidget {
  const _LaneCell(this.lane, this.index, this.name, this.child, this.chosen);
  final LaneState lane;
  final int index;
  final String name;
  final WidgetBuilder child;
  final bool? chosen;

  @override
  State<_LaneCell> createState() => _LaneCellState();
}

class _LaneCellState extends State<_LaneCell> {
  bool _here = false, _lit = false;

  LaneState get _lane => widget.lane;

  @override
  void initState() {
    super.initState();
    _lane._turn.addListener(_turned);
  }

  @override
  void didUpdateWidget(_LaneCell old) {
    super.didUpdateWidget(old);
    if (old.lane == _lane) return;
    old.lane._turn.removeListener(_turned);
    _lane._turn.addListener(_turned);
  }

  @override
  void dispose() {
    _lane._turn.removeListener(_turned);
    super.dispose();
  }

  void _turned() {
    final here = widget.index == _lane.at;
    if (here != _here || (here && _lane.lit) != _lit) setState(() {});
  }

  @override
  Widget build(BuildContext context) {
    final index = widget.index;
    _here = index == _lane.at;
    _lit = _here && _lane.lit;
    if (_here) _lane._cell = context;
    final menu = _lane.holds ? () => _lane.hold(context, index) : null;
    return Semantics(
      button: true,
      label: widget.name,
      focusable: true,
      focused: _lit,
      selected: widget.chosen,
      excludeSemantics: true,
      onTap: () => _lane.open(index),
      onLongPress: menu,
      child: GestureDetector(
        onTap: () => _lane.open(index),
        onLongPress: menu,
        behavior: HitTestBehavior.opaque,
        child: Standing(_lit, child: Builder(builder: widget.child)),
      ),
    );
  }
}

class CouchShelf extends StatefulWidget {
  const CouchShelf({
    required this.memory,
    required this.count,
    required this.width,
    required this.height,
    required this.name,
    required this.cell,
    required this.open,
    this.hold,
    this.id,
    this.space = 40,
    this.edge = 80,
    this.first = false,
    this.leads = false,
    this.keeps = false,
    this.start = 0,
    super.key,
  });
  final Object memory;
  final int count, start;
  final double width, height, space, edge;
  final String Function(int index) name;
  final CouchCell cell;
  final ValueChanged<int> open;
  final CouchHold? hold;
  final Object? Function(int index)? id;
  final bool first, leads, keeps;

  @override
  State<CouchShelf> createState() => _CouchShelfState();
}

class _CouchShelfState extends LaneState<CouchShelf> {
  ScrollController? _scroll;

  @override
  int get count => widget.count;
  @override
  Object get memory => widget.memory;
  @override
  bool get first => widget.first;
  @override
  bool get holds => widget.hold != null;
  @override
  int get pace => 78;
  @override
  void open(int index) => widget.open(index);
  @override
  void hold(BuildContext cell, int index) => widget.hold!(cell, index);

  double get _pitch => widget.width + widget.space;

  @override
  Object? idAt(CouchShelf lane, int index) =>
      index < lane.count ? lane.id?.call(index) : null;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (_scroll != null) return;
    final known = bands?.knows(memory) ?? false;
    if (!known) at = widget.start.clamp(0, math.max(0, count - 1));
    final room = MediaQuery.sizeOf(context).width - widget.edge;
    _scroll = ScrollController(
      initialScrollOffset: widget.leads
          ? at * _pitch
          : math.max(0, (at + 1) * _pitch - room),
    );
  }

  @override
  void dispose() {
    _scroll?.dispose();
    super.dispose();
  }

  @override
  double? get place {
    if (!mounted) return null;
    final box = context.findRenderObject();
    if (box is! RenderBox || !box.attached || !box.hasSize) return null;
    final view = RenderAbstractViewport.maybeOf(box);
    return view == null
        ? box.localToGlobal(Offset.zero).dy
        : view.getOffsetToReveal(box, 0).offset;
  }

  @override
  bool enter({double? across, bool down = true}) =>
      super.enter(across: widget.keeps ? null : across, down: down);

  @override
  int nearest(double across, {required bool down}) {
    final box = context.findRenderObject();
    final scroll = _scroll;
    if (box is! RenderBox || !box.hasSize || scroll == null) return at;
    final rtl = Directionality.of(context) == TextDirection.rtl;
    final local = box.globalToLocal(Offset(across, 0)).dx;
    final inside = rtl ? box.size.width - local : local;
    final gone = scroll.hasClients ? scroll.offset : 0.0;
    final least = ((gone - widget.edge) / _pitch).ceil();
    final most =
        ((gone + box.size.width - widget.edge * 1.5 - widget.width) / _pitch)
            .floor();
    final next = ((inside + gone - widget.edge - widget.width / 2) / _pitch)
        .round();
    return next.clamp(math.max(0, least), math.max(math.max(0, least), most));
  }

  @override
  KeyEventResult arrow(LogicalKeyboardKey key, {required bool quick}) {
    if (!CouchKeys.sideways(key)) return leave(key);
    final back = Directionality.of(context) == TextDirection.rtl
        ? LogicalKeyboardKey.arrowRight
        : LogicalKeyboardKey.arrowLeft;
    final next = at + (key == back ? -1 : 1);
    if (next < 0 || next >= count) return leave(key);
    bands?.turned();
    go(next, quick: quick);
    return KeyEventResult.handled;
  }

  @override
  void moved(int from, {required bool quick}) {
    final scroll = _scroll;
    if (scroll == null || !scroll.hasClients) return;
    final position = scroll.position;
    final start = at * _pitch;
    final least =
        start + widget.width + widget.edge * 2 - position.viewportDimension;
    final now = position.pixels;
    final goal = quick
        ? (at > from ? start : least)
        : now > start
        ? start
        : now < least
        ? least
        : now;
    Follow.to(context, position, goal);
  }

  @override
  Widget build(BuildContext context) => held(
    SizedBox(
      height: widget.height,
      child: ListView.builder(
        key: PageStorageKey(memory),
        controller: _scroll,
        scrollDirection: Axis.horizontal,
        clipBehavior: Clip.none,
        physics: const ClampingScrollPhysics(),
        scrollCacheExtent: ScrollCacheExtent.pixels(_pitch * 2),
        padding: EdgeInsets.symmetric(horizontal: widget.edge),
        itemExtent: _pitch,
        itemCount: count,
        itemBuilder: (context, index) => Align(
          alignment: AlignmentDirectional.topStart,
          child: SizedBox(
            width: widget.width,
            height: widget.height,
            child: cell(
              index,
              widget.name(index),
              (context) => widget.cell(context, index),
            ),
          ),
        ),
      ),
    ),
  );
}
