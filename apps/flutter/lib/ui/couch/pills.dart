import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../tones.dart';
import '../typography.dart';
import '../wp_glyph.dart';
import 'bands.dart';
import 'follow.dart';
import 'lane.dart';
import 'standing.dart';

typedef CouchPillEnd = ({
  String name,
  String value,
  IconData icon,
  void Function(BuildContext button) run,
});

class CouchPills extends StatefulWidget {
  const CouchPills({
    required this.names,
    required this.chosen,
    required this.choose,
    this.end,
    this.edge = 96,
    this.first = false,
    super.key,
  });
  final List<String> names;
  final int chosen;
  final ValueChanged<int> choose;
  final CouchPillEnd? end;
  final double edge;
  final bool first;

  static const rests = Duration(milliseconds: 320);
  static const _tall = 64.0, _size = 26.0;
  static const grow = 14.0;

  static double tall(BuildContext context) =>
      _tall + MediaQuery.textScalerOf(context).scale(_size) - _size;

  static double room(BuildContext context) => tall(context) + grow * 2;

  @override
  State<CouchPills> createState() => _CouchPillsState();
}

class _CouchPillsState extends LaneState<CouchPills> {
  final _seats = <int, GlobalKey>{};
  Timer? _rest;

  int get _end => widget.names.length;

  @override
  int get count => _end + (widget.end == null ? 0 : 1);
  @override
  Object get memory => 'pills';
  @override
  bool get first => widget.first;
  @override
  bool get holds => false;
  @override
  int get pace => 110;
  @override
  void hold(BuildContext cell, int index) {}

  @override
  void initState() {
    super.initState();
    node.addListener(_left);
  }

  @override
  void didChangeDependencies() {
    final arrived = bands == null;
    super.didChangeDependencies();
    if (arrived) at = widget.chosen;
  }

  @override
  void didUpdateWidget(CouchPills old) {
    super.didUpdateWidget(old);
    if (old.chosen != widget.chosen && (at != _end || !lit)) {
      at = widget.chosen;
    }
  }

  @override
  void dispose() {
    _rest?.cancel();
    super.dispose();
  }

  GlobalKey _seat(int index) => _seats[index] ??= GlobalKey();

  void _left() {
    if (!node.hasPrimaryFocus) _settle();
  }

  void _settle() {
    if (_rest == null) return;
    _rest!.cancel();
    _rest = null;
    if (at < _end && at != widget.chosen) widget.choose(at);
  }

  @override
  void open(int index) {
    if (index == _end) {
      final button = _seat(index).currentContext;
      if (button != null) widget.end!.run(button);
      return;
    }
    _rest?.cancel();
    _rest = null;
    if (index != at) setState(() => at = index);
    if (index != widget.chosen) widget.choose(index);
  }

  @override
  double? get place {
    final box = context.findRenderObject();
    if (box is! RenderBox || !box.attached || !box.hasSize) return null;
    final scroll = Scrollable.maybeOf(context, axis: Axis.vertical);
    final view = scroll?.context.findRenderObject();
    if (scroll == null || view is! RenderBox) return null;
    return box.localToGlobal(Offset.zero, ancestor: view).dy +
        scroll.position.pixels;
  }

  @override
  int nearest(double across, {required bool down}) {
    final box = _seats[_end]?.currentContext?.findRenderObject();
    if (widget.end != null && box is RenderBox && box.hasSize) {
      final start = box.localToGlobal(Offset.zero).dx;
      if (across >= start && across <= start + box.size.width) return _end;
    }
    return widget.chosen;
  }

  @override
  bool enter({double? across, bool down = true}) =>
      super.enter(across: across ?? double.negativeInfinity, down: down);

  @override
  KeyEventResult arrow(LogicalKeyboardKey key, {required bool quick}) {
    if (!CouchKeys.sideways(key)) {
      if (_rest == null || key == LogicalKeyboardKey.arrowUp) return leave(key);
      _settle();
      after(() => leave(key));
      return KeyEventResult.handled;
    }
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
    _rest?.cancel();
    _rest = at == _end || at == widget.chosen
        ? null
        : Timer(CouchPills.rests, _settle);
    final seat = _seats[at]?.currentContext;
    if (seat == null) return;
    final along = Scrollable.maybeOf(seat, axis: Axis.horizontal);
    if (along != null) {
      unawaited(
        along.position.ensureVisible(
          seat.findRenderObject()!,
          alignment: .5,
          duration: MediaQuery.disableAnimationsOf(context)
              ? Duration.zero
              : CouchLook.change,
        ),
      );
    }
    final page = Scrollable.maybeOf(context, axis: Axis.vertical);
    if (page != null) Follow.to(page.context, page.position, 0);
  }

  @override
  Widget build(BuildContext context) {
    final here = FocusScope.of(context).hasFocus;
    return held(
      Row(
        children: [
          Expanded(
            child: SingleChildScrollView(
              scrollDirection: Axis.horizontal,
              physics: const ClampingScrollPhysics(),
              padding: EdgeInsets.fromLTRB(
                widget.edge,
                CouchPills.grow,
                24,
                CouchPills.grow,
              ),
              child: Row(
                spacing: 14,
                children: [
                  for (final (i, name) in widget.names.indexed)
                    KeyedSubtree(
                      key: _seat(i),
                      child: cell(
                        i,
                        name,
                        chosen: i == widget.chosen,
                        (context) => _Pill(
                          name,
                          white: lit ? i == at : here && i == widget.chosen,
                          marked: i == widget.chosen,
                        ),
                      ),
                    ),
                ],
              ),
            ),
          ),
          if (widget.end case final end?)
            Padding(
              padding: EdgeInsets.only(right: widget.edge),
              child: KeyedSubtree(
                key: _seat(_end),
                child: cell(
                  _end,
                  '${end.name}, ${end.value}',
                  (context) => _Pill(
                    end.value,
                    icon: end.icon,
                    white: Standing.of(context),
                    quiet: true,
                  ),
                ),
              ),
            ),
        ],
      ),
    );
  }
}

class _Pill extends StatelessWidget {
  const _Pill(
    this.name, {
    required this.white,
    this.icon,
    this.marked = false,
    this.quiet = false,
  });
  final String name;
  final IconData? icon;
  final bool white, marked, quiet;

  @override
  Widget build(BuildContext context) {
    final tall = CouchPills.tall(context);
    final ink = Tones.of(context).ink;
    return Lifted(
      radius: tall / 2,
      by: 1.06,
      tilt: 0,
      child: Container(
        height: tall,
        alignment: Alignment.center,
        padding: EdgeInsets.symmetric(horizontal: quiet ? 24 : 32),
        decoration: BoxDecoration(
          color: white
              ? Tones.focused.canvas
              : quiet
              ? null
              : ink.withValues(alpha: marked ? .26 : .12),
          borderRadius: BorderRadius.circular(tall / 2),
        ),
        child: LitInk(
          white,
          child: Builder(
            builder: (context) {
              final color = white
                  ? Tones.focused.ink
                  : ink.withValues(alpha: quiet ? .66 : 1);
              return Row(
                mainAxisSize: MainAxisSize.min,
                spacing: 10,
                children: [
                  if (icon case final mark?)
                    WpGlyph(mark, size: 26, color: color),
                  text(
                    name,
                    CouchPills._size,
                    weight: FontWeight.w600,
                    tracking: -.2,
                    lines: 1,
                    color: color,
                  ),
                ],
              );
            },
          ),
        ),
      ),
    );
  }
}
