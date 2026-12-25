import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../tones.dart';
import '../typography.dart';
import '../wp_glyph.dart';
import 'bands.dart';
import 'keeper.dart';
import 'standing.dart';

typedef SideItem = ({Object id, String name, IconData icon, String? heading});

class CouchSideList extends StatefulWidget {
  const CouchSideList({
    required this.items,
    required this.chosen,
    required this.choose,
    required this.into,
    this.top = 0,
    this.bottom = 0,
    this.first = false,
    super.key,
  });
  final List<SideItem> items;
  final Object chosen;
  final ValueChanged<Object> choose;
  final VoidCallback into;
  final double top, bottom;
  final bool first;

  static const start = 80.0, wide = 316.0;
  static const rests = Duration(milliseconds: 300);

  @override
  State<CouchSideList> createState() => CouchSideListState();
}

class CouchSideListState extends State<CouchSideList> {
  static const _tall = 74.0, _step = 76.0, _heading = 74.0, _pace = 90;
  final _node = FocusNode(debugLabel: 'Side list');
  final _scroll = ScrollController();
  final _steps = Stopwatch()..start();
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
    FocusKeeper.forget(_node);
    _node.dispose();
    _scroll.dispose();
    super.dispose();
  }

  void enter() => _node.requestFocus();

  void _moved() {
    if (!_node.hasPrimaryFocus) _settle();
    setState(() {});
  }

  void _settle() {
    _rest?.cancel();
    _rest = null;
    if (_at != widget.chosen) widget.choose(_at);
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
      _scaled(_step) + (item.heading == null ? 0 : _scaled(_heading));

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
      if (!again) _settle();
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
      return KeyEventResult.handled;
    }
    if (!CouchKeys.upright(key)) return KeyEventResult.ignored;
    if (again && _steps.elapsedMilliseconds < _pace) {
      return KeyEventResult.handled;
    }
    _steps.reset();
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
    _settle();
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
            for (final item in widget.items) ...[
              if (item.heading case final heading?)
                Container(
                  height: _scaled(_heading),
                  alignment: AlignmentDirectional.centerStart,
                  padding: const EdgeInsetsDirectional.only(start: 20),
                  child: text(
                    heading,
                    24,
                    weight: FontWeight.w600,
                    color: Tones.of(context).ink.withValues(alpha: .5),
                  ),
                ),
              SizedBox(
                height: _scaled(_step),
                child: _row(context, item, here: here),
              ),
            ],
          ],
        ),
      ),
    );
  }

  Widget _row(BuildContext context, SideItem item, {required bool here}) {
    final at = item.id == _at;
    final white = here && at;
    final kept = !here && item.id == widget.chosen;
    final ink = Tones.of(context).ink;
    final color = white
        ? Tones.focused.ink
        : ink.withValues(alpha: kept ? 1 : .74);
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
              width: CouchSideList.wide,
              height: _scaled(_tall),
              padding: const EdgeInsetsDirectional.only(start: 20, end: 18),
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
              child: Row(
                spacing: 20,
                children: [
                  WpGlyph(item.icon, size: 29, color: color),
                  Expanded(
                    child: text(
                      item.name,
                      26,
                      weight: FontWeight.w500,
                      tracking: -.2,
                      lines: 1,
                      color: color,
                    ),
                  ),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}
