import 'dart:math' as math;

import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

import '../../domain/letter_steps.dart';
import 'bands.dart';
import 'follow.dart';
import 'lane.dart';
import 'letter_run.dart';

class CouchGridHandle {
  _CouchGridState? _grid;
  final run = LetterRun();

  int get at => _grid?.at ?? 0;
  bool enter() => _grid?.enter() ?? false;
  bool get focused => _grid?.node.hasPrimaryFocus ?? false;
  void bring(int index) => _grid?._bring(index);
  void dispose() => run.dispose();
}

class CouchGrid extends StatefulWidget {
  const CouchGrid({
    required this.memory,
    required this.count,
    required this.columns,
    required this.height,
    required this.name,
    required this.cell,
    required this.open,
    this.hold,
    this.id,
    this.reached,
    this.handle,
    this.space = 44,
    this.between = 48,
    this.edge = 80,
    this.roomAbove = CouchBand.roomAbove,
    this.first = false,
    this.start = 0,
    this.letters,
    this.stays = false,
    super.key,
  });
  final Object memory;
  final int count, columns, start;
  final double height, space, between, edge, roomAbove;
  final String Function(int index) name;
  final CouchCell cell;
  final ValueChanged<int> open;
  final CouchHold? hold;
  final Object? Function(int index)? id;
  final ValueChanged<int>? reached;
  final CouchGridHandle? handle;
  final bool first, stays;
  final LetterSteps? letters;

  static double cellWidth(
    double width,
    int columns, {
    double space = 44,
    double edge = 80,
  }) => (width - edge * 2 - space * (columns - 1)) / columns;

  @override
  State<CouchGrid> createState() => _CouchGridState();
}

class _CouchGridState extends LaneState<CouchGrid> implements LetterGrid {
  int? _column;

  static const _hurry = 14, _rush = 34;

  @override
  int get count => widget.count;
  @override
  Object get memory => widget.memory;
  @override
  bool get first => widget.first;
  @override
  bool get holds => widget.hold != null;
  @override
  int get pace => 104;
  @override
  Object? idAt(CouchGrid lane, int index) =>
      index < lane.count ? lane.id?.call(index) : null;
  @override
  void open(int index) => widget.open(index);
  @override
  void hold(BuildContext cell, int index) => widget.hold!(cell, index);

  double get _pitch => widget.height + widget.between;

  double? get _start {
    if (!mounted) return null;
    final grid = context.findRenderObject();
    return grid is RenderSliver && grid.attached && grid.geometry != null
        ? grid.constraints.precedingScrollExtent
        : null;
  }

  @override
  void initState() {
    super.initState();
    widget.handle?._grid = this;
  }

  @override
  void didUpdateWidget(CouchGrid old) {
    super.didUpdateWidget(old);
    if (old.handle != widget.handle) old.handle?._grid = null;
    widget.handle?._grid = this;
  }

  @override
  void dispose() {
    _run?.leave(this);
    if (widget.handle?._grid == this) widget.handle?._grid = null;
    super.dispose();
  }

  LetterRun? get _run => widget.handle?.run;
  @override
  LetterSteps? get letters => widget.letters;

  @override
  void pass(int index) {
    final from = at;
    _column = null;
    bands?.turned();
    turn(() => at = index.clamp(0, count - 1));
    bands?.remember(memory, at);
    if (!MediaQuery.disableAnimationsOf(context)) _glide(from);
  }

  @override
  void land() {
    if (!mounted) return;
    widget.reached?.call(at);
    if (MediaQuery.disableAnimationsOf(context)) _glide(at);
  }

  void _glide(int from) {
    final scroll = Scrollable.maybeOf(context, axis: Axis.vertical);
    final start = _start;
    if (scroll == null || start == null) return;
    final position = scroll.position;
    final goal = (start + at ~/ widget.columns * _pitch - widget.roomAbove)
        .clamp(position.minScrollExtent, position.maxScrollExtent);
    final far = position.viewportDimension * .7;
    final fast = _leap > 1 || (_run?.passing.value ?? false);
    final above = math.min(far, fast ? widget.roomAbove : _pitch);
    final below = fast
        ? math.min(
            far,
            position.viewportDimension - widget.roomAbove - widget.height,
          )
        : far;
    if (goal - position.pixels > below) position.jumpTo(goal - below);
    if (position.pixels - goal > above) position.jumpTo(goal + above);
    Follow.to(scroll.context, position, goal, firm: true);
  }

  @override
  void left() => _run?.release();

  @override
  void shifted() => _column = null;

  @override
  KeyEventResult key(FocusNode node, KeyEvent event) {
    final run = _run;
    if (run == null) return super.key(node, event);
    if (event is KeyDownEvent) run.release();
    if (CouchKeys.upright(event.logicalKey)) {
      final down = event.logicalKey == LogicalKeyboardKey.arrowDown;
      switch (event) {
        case KeyDownEvent():
          run.press(this, down: down);
        case KeyRepeatEvent():
          run.again(this, down: down);
          if (run.passing.value) return KeyEventResult.handled;
        case KeyUpEvent():
          run.release();
      }
    }
    return super.key(node, event);
  }

  void _bring(int index) {
    if (count == 0) return;
    final next = index.clamp(0, count - 1);
    _column = null;
    bands?.turned();
    turn(() => at = next);
    bands?.remember(memory, next);
    widget.reached?.call(next);
    final position = Scrollable.maybeOf(context, axis: Axis.vertical)?.position;
    final start = _start;
    if (position == null || start == null) return;
    position.jumpTo(
      (start + next ~/ widget.columns * _pitch - widget.roomAbove).clamp(
        position.minScrollExtent,
        position.maxScrollExtent,
      ),
    );
  }

  @override
  void didChangeDependencies() {
    final arrived = bands == null;
    super.didChangeDependencies();
    if (arrived && !(bands?.knows(memory) ?? false)) {
      at = widget.start.clamp(0, math.max(0, count - 1));
    }
  }

  @override
  double? get place => _start;

  @override
  int nearest(double across, {required bool down}) {
    final wide = MediaQuery.sizeOf(context).width;
    final box = Scrollable.maybeOf(
      context,
      axis: Axis.vertical,
    )?.context.findRenderObject();
    final (left, room) = box is RenderBox && box.hasSize
        ? (box.localToGlobal(Offset.zero).dx, box.size.width)
        : (0.0, wide);
    final width = CouchGrid.cellWidth(
      room,
      widget.columns,
      space: widget.space,
      edge: widget.edge,
    );
    final column =
        ((across - left - widget.edge - width / 2) / (width + widget.space))
            .round()
            .clamp(0, widget.columns - 1);
    _column = column;
    final row = down ? 0 : (count - 1) ~/ widget.columns;
    return row * widget.columns + column;
  }

  int get _leap => repeats > _rush
      ? 3
      : repeats > _hurry
      ? 2
      : 1;

  @override
  KeyEventResult arrow(LogicalKeyboardKey key, {required bool quick}) {
    final across = widget.columns;
    if (CouchKeys.sideways(key)) {
      final back = Directionality.of(context) == TextDirection.rtl
          ? LogicalKeyboardKey.arrowRight
          : LogicalKeyboardKey.arrowLeft;
      final step = key == back ? -1 : 1;
      final next = at + step;
      if (next < 0 || next >= count || next ~/ across != at ~/ across) {
        return leave(key);
      }
      _column = null;
      bands?.turned();
      go(next, quick: false);
      return KeyEventResult.handled;
    }
    return _rows(
          key == LogicalKeyboardKey.arrowUp ? -_leap : _leap,
          quick: quick,
        )
        ? KeyEventResult.handled
        : quick && widget.stays
        ? KeyEventResult.handled
        : leave(key);
  }

  void _keepUp(int row) {
    final position = Scrollable.maybeOf(context, axis: Axis.vertical)?.position;
    final start = _start;
    if (position == null || start == null) return;
    final furthest = start + (row + 1) * _pitch - widget.roomAbove;
    if (position.pixels > furthest) position.jumpTo(furthest);
  }

  bool _rows(int by, {required bool quick}) {
    final across = widget.columns;
    final row = at ~/ across, last = (count - 1) ~/ across;
    final next = (row + by).clamp(0, last);
    if (next == row) return false;
    final column = _column ??= at % across;
    if (by < 0) _keepUp(next);
    go(math.min(next * across + column, count - 1), quick: quick);
    return true;
  }

  static final _pageUp = {
    LogicalKeyboardKey.pageUp,
    LogicalKeyboardKey.channelUp,
    LogicalKeyboardKey.mediaRewind,
  };
  static final _pageDown = {
    LogicalKeyboardKey.pageDown,
    LogicalKeyboardKey.channelDown,
    LogicalKeyboardKey.mediaFastForward,
  };
  static final _plain = {
    LogicalKeyboardKey.pageUp,
    LogicalKeyboardKey.pageDown,
  };

  @override
  KeyEventResult page(LogicalKeyboardKey key, {required bool quick}) {
    final down = _pageDown.contains(key);
    if (!down && !_pageUp.contains(key)) return KeyEventResult.ignored;
    if (!_plain.contains(key) && (widget.letters?.useful ?? false)) {
      if (!quick) _run?.jump(this, down: down);
      return KeyEventResult.handled;
    }
    final screen = MediaQuery.sizeOf(context).height;
    final rows = math.max(1, (screen - widget.roomAbove) ~/ _pitch);
    _rows(down ? rows : -rows, quick: true);
    return KeyEventResult.handled;
  }

  @override
  void moved(int from, {required bool quick}) {
    widget.reached?.call(at);
    final scroll = Scrollable.maybeOf(context, axis: Axis.vertical);
    final start = _start;
    if (scroll == null || start == null) return;
    final position = scroll.position;
    final screen = position.viewportDimension;
    final below = CouchBand.roomBelow(context);
    final row = start + at ~/ widget.columns * _pitch;
    final top = row - widget.roomAbove;
    final bottom = row + widget.height + below - screen;
    final now = position.pixels;
    final goal = quick && at != from
        ? (at > from ? top : math.min(top, bottom))
        : row + widget.height + below <= screen
        ? 0.0
        : now > top
        ? top
        : now < bottom
        ? bottom
        : now;
    Follow.to(scroll.context, position, goal, firm: quick);
  }

  @override
  Widget build(BuildContext context) => held(
    SliverPadding(
      padding: EdgeInsets.symmetric(horizontal: widget.edge),
      sliver: SliverGrid.builder(
        gridDelegate: SliverGridDelegateWithFixedCrossAxisCount(
          crossAxisCount: widget.columns,
          crossAxisSpacing: widget.space,
          mainAxisSpacing: widget.between,
          mainAxisExtent: widget.height,
        ),
        itemCount: count,
        itemBuilder: (context, index) => cell(
          index,
          widget.name(index),
          (context) => widget.cell(context, index),
        ),
      ),
    ),
  );
}
