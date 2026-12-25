import 'dart:math' as math;

import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import 'bands.dart';
import 'follow.dart';
import 'keeper.dart';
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
  bool lit = false, nested = false;
  final _steps = Stopwatch()..start();
  int repeats = 0;

  int get count;
  Object get memory;
  bool get first;
  bool get holds;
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
      nested = CouchBand.holds(context);
      bands = CouchBands.of(context);
      if (!nested) bands?.add(this);
      at = math.max(0, math.min(bands?.placeOf(memory) ?? 0, count - 1));
    }
  }

  @override
  void didUpdateWidget(T oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (at >= count) at = math.max(0, count - 1);
  }

  @override
  void dispose() {
    keys.cancel();
    bands?.remove(this);
    FocusKeeper.forget(node);
    node.dispose();
    super.dispose();
  }

  void _changed() {
    if (!mounted || node.hasPrimaryFocus == lit) return;
    setState(() => lit = node.hasPrimaryFocus);
    if (!lit) return keys.cancel();
    after(() => moved(at, quick: false));
  }

  void after(VoidCallback run) => WidgetsBinding.instance
    ..addPostFrameCallback((_) {
      if (mounted && lit) run();
    })
    ..ensureVisualUpdate();

  @override
  bool enter() {
    if (count == 0) return false;
    node.requestFocus();
    return true;
  }

  void go(int index, {required bool quick}) {
    final from = at;
    if (index == from) return;
    keys.cancel();
    setState(() => at = index);
    bands?.remember(memory, index);
    after(() => moved(from, quick: quick));
  }

  bool paced(KeyEvent event, int milliseconds) {
    if (event is KeyDownEvent) {
      repeats = 0;
      _steps.reset();
      return true;
    }
    if (_steps.elapsedMilliseconds < milliseconds) return false;
    _steps.reset();
    repeats++;
    return true;
  }

  int get pace;

  KeyEventResult key(FocusNode _, KeyEvent event) {
    if (keys.handle(event) == KeyEventResult.handled) {
      return KeyEventResult.handled;
    }
    final key = event.logicalKey;
    if (!CouchKeys.moves(event) ||
        !CouchKeys.sideways(key) && !CouchKeys.upright(key)) {
      return KeyEventResult.ignored;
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
    _ when CouchEdge.of(context) == key => KeyEventResult.ignored,
    _ => KeyEventResult.handled,
  };

  Widget cell(int index, String name, WidgetBuilder child) => Builder(
    builder: (context) {
      final on = lit && index == at;
      if (index == at) _cell = context;
      final menu = holds ? () => hold(context, index) : null;
      return Semantics(
        button: true,
        label: name,
        focusable: true,
        focused: on,
        excludeSemantics: true,
        onTap: () => open(index),
        onLongPress: menu,
        child: GestureDetector(
          onTap: () => open(index),
          onLongPress: menu,
          behavior: HitTestBehavior.opaque,
          child: Standing(on, child: Builder(builder: child)),
        ),
      );
    },
  );

  Widget held(Widget child) => Focus(
    focusNode: node,
    autofocus: first,
    includeSemantics: false,
    onKeyEvent: key,
    child: child,
  );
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
    this.space = 44,
    this.edge = 96,
    this.first = false,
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
  final bool first;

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
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (_scroll != null) return;
    final known = bands?.knows(memory) ?? false;
    if (!known) at = widget.start.clamp(0, math.max(0, count - 1));
    final room = MediaQuery.sizeOf(context).width - widget.edge;
    _scroll = ScrollController(
      initialScrollOffset: math.max(0, (at + 1) * _pitch - room),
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
  KeyEventResult arrow(LogicalKeyboardKey key, {required bool quick}) {
    if (!CouchKeys.sideways(key)) return leave(key);
    final back = Directionality.of(context) == TextDirection.rtl
        ? LogicalKeyboardKey.arrowRight
        : LogicalKeyboardKey.arrowLeft;
    final next = at + (key == back ? -1 : 1);
    if (next < 0 || next >= count) return leave(key);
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
