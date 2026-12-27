import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../tones.dart';
import '../typography.dart';
import 'bands.dart';
import 'keeper.dart';
import 'key_pace.dart';
import 'standing.dart';

typedef SideItem = ({Object id, String name, bool small, String? heading});

class CouchSideList extends StatefulWidget {
  const CouchSideList({
    required this.items,
    required this.chosen,
    required this.choose,
    required this.into,
    this.acts = const {},
    this.top = 0,
    this.bottom = 0,
    this.first = false,
    super.key,
  });
  final List<SideItem> items;
  final Object chosen;
  final ValueChanged<Object> choose;
  final VoidCallback into;
  final Map<Object, VoidCallback> acts;
  final double top, bottom;
  final bool first;

  static const wide = 330.0, widest = 366.0;
  static const _longest = 350.0;
  static const rests = Duration(milliseconds: 300);

  @override
  State<CouchSideList> createState() => CouchSideListState();
}

class CouchSideListState extends State<CouchSideList> {
  static const _tall = 74.0,
      _step = 74.0,
      _less = 68.0,
      _heading = 61.0,
      _pace = 90,
      _vanishes = 44.0;
  final _node = FocusNode(debugLabel: 'Side list');
  final _scroll = ScrollController();
  final _steps = KeyPace();
  Timer? _rest;
  late Object _at = widget.chosen;

  int get _index {
    final at = widget.items.indexWhere((item) => item.id == _at);
    return at < 0 ? 0 : at;
  }

  @override
  void initState() {
    super.initState();
    _node.addListener(_moved);
    if (widget.first) FocusKeeper.want(_node);
  }

  @override
  void didUpdateWidget(CouchSideList oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.chosen != widget.chosen && _rest == null) _at = widget.chosen;
  }

  @override
  void dispose() {
    _rest?.cancel();
    _steps.dispose();
    FocusKeeper.forget(_node);
    _node.dispose();
    _scroll.dispose();
    super.dispose();
  }

  bool get here => _node.hasPrimaryFocus;

  void enter() => _node.requestFocus();

  void _moved() {
    if (!_node.hasPrimaryFocus) _settle();
    setState(() {
      final leaves =
          !_node.hasPrimaryFocus && ModalRoute.isCurrentOf(context) != false;
      if (leaves) _at = widget.chosen;
    });
  }

  void _settle() {
    _rest?.cancel();
    _rest = null;
    if (widget.acts.containsKey(_at)) return;
    if (_at != widget.chosen) widget.choose(_at);
  }

  void _press() {
    final act = widget.acts[_at];
    act == null ? _settle() : act();
  }

  void _go(int index) {
    setState(() => _at = widget.items[index].id);
    _rest?.cancel();
    _rest = Timer(CouchSideList.rests, _settle);
    _reveal(index);
  }

  double _topOf(int index) {
    var top = 0.0;
    for (final item in widget.items.take(index)) {
      top += _stepOf(item);
    }
    return top;
  }

  double _stepOf(SideItem item) =>
      _rowOf(item) + (item.heading == null ? 0 : _scaled(_heading));

  double _rowOf(SideItem item) => _scaled(item.small ? _less : _step);

  double _scaled(double size) =>
      size + (MediaQuery.textScalerOf(context).scale(26) - 26) * 1.2;

  void _reveal(int index) {
    if (!_scroll.hasClients) return;
    final position = _scroll.position;
    final top = _topOf(index), middle = position.viewportDimension / 2;
    final goal = (widget.top + top - middle).clamp(
      position.minScrollExtent,
      position.maxScrollExtent,
    );
    if ((goal - position.pixels).abs() < 1) return;
    if (MediaQuery.disableAnimationsOf(context)) {
      position.jumpTo(goal);
      return;
    }
    unawaited(
      position.animateTo(
        goal,
        duration: CouchLook.change,
        curve: Curves.easeOutCubic,
      ),
    );
  }

  KeyEventResult _key(FocusNode _, KeyEvent event) {
    final key = event.logicalKey;
    if (!CouchKeys.moves(event)) return KeyEventResult.ignored;
    final again = event is KeyRepeatEvent;
    if (key == LogicalKeyboardKey.select || key == LogicalKeyboardKey.enter) {
      if (!again) _press();
      return KeyEventResult.handled;
    }
    if (CouchKeys.sideways(key)) {
      final inward = Directionality.of(context) == TextDirection.rtl
          ? LogicalKeyboardKey.arrowLeft
          : LogicalKeyboardKey.arrowRight;
      if (key == inward && !again) {
        _settle();
        WidgetsBinding.instance
          ..addPostFrameCallback((_) {
            if (mounted && _node.hasPrimaryFocus) widget.into();
          })
          ..ensureVisualUpdate();
      }
      return key == inward || again
          ? KeyEventResult.handled
          : KeyEventResult.ignored;
    }
    if (!CouchKeys.upright(key)) return KeyEventResult.ignored;
    if (!again) _steps.begin(_pace);
    if (again && !_steps.step(_pace)) return KeyEventResult.handled;
    final next = _index + (key == LogicalKeyboardKey.arrowDown ? 1 : -1);
    if (next < 0) {
      return again ? KeyEventResult.handled : KeyEventResult.ignored;
    }
    if (next < widget.items.length) _go(next);
    return KeyEventResult.handled;
  }

  void _tap(Object id) {
    _node.requestFocus();
    setState(() => _at = id);
    _press();
  }

  @override
  Widget build(BuildContext context) {
    final here = _node.hasPrimaryFocus;
    return Focus(
      focusNode: _node,
      autofocus: widget.first,
      includeSemantics: false,
      onKeyEvent: _key,
      child: SingleChildScrollView(
        controller: _scroll,
        clipBehavior: Clip.none,
        physics: const ClampingScrollPhysics(),
        padding: EdgeInsets.only(top: widget.top, bottom: widget.bottom),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            for (final (i, item) in widget.items.indexed) ...[
              if (item.heading case final heading?)
                _fading(
                  _topOf(i),
                  Container(
                    height: _scaled(_heading),
                    alignment: AlignmentDirectional.centerStart,
                    padding: const EdgeInsetsDirectional.only(
                      start: 36,
                      top: 10,
                    ),
                    child: text(
                      heading,
                      23,
                      weight: FontWeight.w600,
                      color: Tones.of(context).ink.withValues(alpha: .5),
                    ),
                  ),
                ),
              _fading(
                _topOf(i) + _stepOf(item) - _rowOf(item),
                SizedBox(
                  height: _rowOf(item),
                  child: _row(context, item, here: here),
                ),
              ),
            ],
          ],
        ),
      ),
    );
  }

  Widget _fading(double top, Widget child) => AnimatedBuilder(
    animation: _scroll,
    builder: (context, child) {
      final gone = _scroll.hasClients ? _scroll.offset - top : 0.0;
      return Opacity(
        opacity: 1 - (gone / _vanishes).clamp(0.0, 1.0),
        child: child,
      );
    },
    child: child,
  );

  Widget _row(BuildContext context, SideItem item, {required bool here}) {
    final at = item.id == _at;
    final white = here && at;
    final kept = !here && item.id == widget.chosen;
    final ink = Tones.of(context).ink;
    final color = white ? Tones.focused.ink : ink;
    return Semantics(
      button: true,
      label: item.name,
      selected: item.id == widget.chosen,
      focusable: true,
      focused: white,
      excludeSemantics: true,
      onTap: () => _tap(item.id),
      child: GestureDetector(
        onTap: () => _tap(item.id),
        behavior: HitTestBehavior.opaque,
        child: Align(
          alignment: AlignmentDirectional.centerStart,
          child: Standing(
            white,
            child: Container(
              constraints: const BoxConstraints(minWidth: CouchSideList.wide),
              height: _scaled(_tall),
              padding: const EdgeInsetsDirectional.only(start: 36, end: 24),
              decoration: BoxDecoration(
                color: white
                    ? Tones.focused.canvas
                    : kept
                    ? ink.withValues(alpha: .16)
                    : null,
                borderRadius: BorderRadius.circular(_scaled(_tall) / 2),
                boxShadow: white
                    ? const [
                        BoxShadow(
                          color: Color(0x59000000),
                          blurRadius: 28,
                          offset: Offset(0, 12),
                        ),
                      ]
                    : null,
              ),
              child: Align(
                alignment: AlignmentDirectional.centerStart,
                widthFactor: 1,
                child: FittedBox(
                  fit: BoxFit.scaleDown,
                  child: ConstrainedBox(
                    constraints: BoxConstraints(
                      maxWidth: MediaQuery.textScalerOf(
                        context,
                      ).scale(CouchSideList._longest),
                    ),
                    child: text(
                      item.name,
                      27,
                      weight: at ? FontWeight.w700 : FontWeight.w600,
                      tracking: -.2,
                      lines: 1,
                      color: color,
                    ),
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
