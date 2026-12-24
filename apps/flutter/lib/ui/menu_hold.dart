import 'dart:async';

import 'package:flutter/gestures.dart' show kTouchSlop;
import 'package:material_ui/material_ui.dart';

import 'haptics.dart';
import 'hold_slide.dart';
import 'menu_look.dart';
import 'motion.dart';
import 'press.dart';

class MenuHold extends StatefulWidget {
  const MenuHold({required this.child, super.key});
  final Widget child;

  static MenuHoldState? of(BuildContext context) =>
      context.findAncestorStateOfType<MenuHoldState>();

  @override
  State<MenuHold> createState() => MenuHoldState();
}

class MenuHoldState extends State<MenuHold> with TickerProviderStateMixin {
  final _rows = <MenuChoiceState>[];
  final _fill = _Fill();
  MenuChoiceState? _held;
  int? _finger;
  Offset? _down;
  bool _drags = false, _passed = false;
  Timer? _rests;

  static final _open = <MenuHoldState>[];

  @override
  void initState() {
    super.initState();
    _open.add(this);
  }

  bool get _scrolls {
    final all = Scrollable.maybeOf(context)?.position;
    return all != null && all.hasContentDimensions && all.maxScrollExtent > 0;
  }

  void _touched(PointerDownEvent event) {
    if (_finger != null) return;
    _finger = event.pointer;
    _down = event.position;
    _drags = _passed = false;
  }

  void _moved(PointerMoveEvent event) {
    if (event.pointer != _finger) return;
    if (!_drags) {
      if ((event.position - _down!).distance <= kTouchSlop || _scrolls) return;
      _drags = true;
    }
    final all = _over, row = _rowUnder(event.position);
    if (row == all._held) return;
    if (row != null) Haptics.selection();
    all.hold(row);
    _rests?.cancel();
    if (row?.widget.rests case final rests?) {
      _rests = Timer(MenuChoice.rest, () {
        all.hold(null);
        _passed = true;
        rests();
      });
    }
  }

  MenuHoldState get _over => _passed ? _open.last : this;

  MenuChoiceState? _rowUnder(Offset finger) {
    final row = _over._rowAt(finger);
    return _passed && !(row?.widget.slides ?? false) ? null : row;
  }

  void _lifted(PointerEvent event) {
    if (event.pointer != _finger) return;
    _rests?.cancel();
    final row = _drags && event is PointerUpEvent
        ? _rowUnder(event.position)
        : null;
    _finger = null;
    if (_drags) _over.hold(null);
    _drags = _passed = false;
    row?.widget.run();
  }

  MenuChoiceState? _rowAt(Offset finger) {
    final all = context.findRenderObject();
    if (all is! RenderBox || !all.hasSize) return null;
    final at = all.globalToLocal(finger);
    return _rows
        .where((row) => placeOf(row)?.contains(at) ?? false)
        .firstOrNull;
  }

  Rect? placeOf(MenuChoiceState row) {
    final box = row.context.findRenderObject(),
        all = context.findRenderObject();
    if (box is! RenderBox || !box.hasSize || all == null) return null;
    return box.localToGlobal(Offset.zero, ancestor: all) & box.size;
  }

  List<Rect> get places => [for (final row in _rows) ?placeOf(row)];

  void hold(MenuChoiceState? row) {
    if (row == _held) return;
    _held = row;
    _fill.move(
      row == null ? null : placeOf(row),
      this,
      still: MediaQuery.disableAnimationsOf(context),
    );
  }

  void letGo(MenuChoiceState row) {
    if (_held == row) hold(null);
  }

  void _left(MenuChoiceState row) {
    _rows.remove(row);
    if (_held == row) _held = null;
  }

  @override
  void dispose() {
    _open.remove(this);
    _rests?.cancel();
    _fill.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => Listener(
    onPointerDown: _touched,
    onPointerMove: _moved,
    onPointerUp: _lifted,
    onPointerCancel: _lifted,
    child: Stack(
      children: [
        Positioned.fill(
          child: RepaintBoundary(
            child: CustomPaint(
              painter: _FillPainter(_fill, MenuLook.of(context).held),
            ),
          ),
        ),
        widget.child,
      ],
    ),
  );
}

class _Fill extends ChangeNotifier {
  AnimationController? _glide, _shown;
  Rect? _from, _to;

  double get strength => _shown?.value ?? 0;
  Rect? get area => Rect.lerp(_from, _to, _glide?.value ?? 1);

  void move(Rect? next, TickerProvider ticker, {required bool still}) {
    final shown = _shown ??= AnimationController(
      vsync: ticker,
      duration: const Duration(milliseconds: 90),
      reverseDuration: const Duration(milliseconds: 220),
    )..addListener(notifyListeners);
    final glide = _glide ??= AnimationController.unbounded(
      vsync: ticker,
      value: 1,
    )..addListener(notifyListeners);
    if (next == null) {
      shown.reverse();
      return;
    }
    if (shown.value == 0 || still) {
      _from = next;
      glide.value = 1;
    } else {
      _from = area;
      glide.value = 0;
    }
    _to = next;
    if (glide.value == 0) {
      glide.spring(1, UiSpring.slide, still: still, speed: 0);
    }
    shown.forward();
  }

  @override
  void dispose() {
    _glide?.dispose();
    _shown?.dispose();
    super.dispose();
  }
}

class _FillPainter extends CustomPainter {
  const _FillPainter(this.fill, this.color) : super(repaint: fill);
  final _Fill fill;
  final Color color;

  @override
  void paint(Canvas canvas, Size size) {
    final area = fill.area;
    if (area == null || fill.strength == 0) return;
    canvas.drawRSuperellipse(
      RSuperellipse.fromRectAndRadius(
        area,
        const Radius.circular(MenuLook.round),
      ),
      Paint()..color = color.withValues(alpha: color.a * fill.strength),
    );
  }

  @override
  bool shouldRepaint(_FillPainter old) =>
      old.fill != fill || old.color != color;
}

class MenuChoice extends StatefulWidget {
  const MenuChoice(
    this.name,
    this.run, {
    required this.child,
    this.slides = true,
    this.rests,
    super.key,
  });
  static const rest = Duration(milliseconds: 600);
  final bool slides;
  final VoidCallback? rests;
  final String name;
  final VoidCallback run;
  final Widget child;

  @override
  State<MenuChoice> createState() => MenuChoiceState();
}

class MenuChoiceState extends State<MenuChoice> {
  MenuHoldState? _all;
  Offset? _down;

  @override
  void initState() {
    super.initState();
    _all = MenuHold.of(context)?.._rows.add(this);
  }

  @override
  void dispose() {
    _all?._left(this);
    super.dispose();
  }

  void _drop() {
    if (_down == null) return;
    _down = null;
    _all?.letGo(this);
  }

  @override
  Widget build(BuildContext context) => Listener(
    onPointerDown: (event) {
      _down = event.position;
      _all?.hold(this);
    },
    onPointerMove: (event) {
      if (_down case final at?
          when (_all?._scrolls ?? true) &&
              (event.position - at).distance > kTouchSlop) {
        _drop();
      }
    },
    onPointerUp: (_) => _drop(),
    onPointerCancel: (_) => _drop(),
    child: Press(
      widget.name,
      widget.run,
      SlideRow(
        run: widget.slides ? widget.run : () {},
        builder: (_, {required under}) =>
            _Under(this, under: under && widget.slides, child: widget.child),
      ),
      pointerFeedback: false,
      radius: MenuLook.round,
    ),
  );
}

class _Under extends StatefulWidget {
  const _Under(this.row, {required this.under, required this.child});
  final MenuChoiceState row;
  final bool under;
  final Widget child;

  @override
  State<_Under> createState() => _UnderState();
}

class _UnderState extends State<_Under> {
  Timer? _rests;

  @override
  void dispose() {
    _rests?.cancel();
    super.dispose();
  }

  @override
  void didUpdateWidget(_Under old) {
    super.didUpdateWidget(old);
    if (old.under == widget.under) return;
    _rests?.cancel();
    if (widget.under) {
      if (widget.row.widget.rests case final rests?) {
        _rests = Timer(MenuChoice.rest, rests);
      }
      widget.row._all?.hold(widget.row);
    } else {
      widget.row._all?.letGo(widget.row);
    }
  }

  @override
  Widget build(BuildContext context) => widget.child;
}
