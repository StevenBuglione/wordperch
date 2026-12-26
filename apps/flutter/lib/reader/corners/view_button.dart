import 'dart:async';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../data/reading_settings.dart';
import '../../domain/drop_split.dart';
import '../../kit.dart';
import '../../ui/faded_glass.dart';
import '../../ui/glass_hold.dart';
import '../../ui/glass_pane.dart';
import '../../ui/haptics.dart';
import '../../ui/heard_focus.dart';
import '../../ui/row_ring.dart';
import '../i18n/language.dart';
import 'icons.dart';
import 'reach.dart';

class ViewButton extends StatefulWidget {
  const ViewButton({
    required this.way,
    required this.home,
    required this.choose,
    this.opened,
    super.key,
  });
  final ReadingWay way;
  final Offset home;
  final ValueChanged<ReadingWay> choose;
  final void Function({required bool open, required VoidCallback close})?
  opened;

  @override
  State<ViewButton> createState() => ViewButtonState();
}

class _Drop {
  _Drop(TickerProvider ticker)
    : out = AnimationController.unbounded(vsync: ticker),
      swell = AnimationController.unbounded(vsync: ticker),
      name = AnimationController.unbounded(vsync: ticker);
  final AnimationController out, swell, name;
  late ReadingWay way;

  void dispose() {
    out.dispose();
    swell.dispose();
    name.dispose();
  }
}

class ViewButtonState extends State<ViewButton> with TickerProviderStateMixin {
  late final _hold = GlassHold(this);
  late final _drops = [_Drop(this), _Drop(this)];
  late final _seen = AnimationController(vsync: this, duration: crossfade);
  late final Listenable _motion = Listenable.merge([
    _hold.motion,
    _seen,
    for (final drop in _drops) ...[drop.out, drop.swell, drop.name],
  ]);
  late var _face = widget.way;
  Timer? _wait;
  int? _pointer;
  Offset _from = Offset.zero;
  bool _open = false, _still = false, _wasOpen = false, _slid = false;
  bool _named = false;
  _Drop? _under, _picked;

  bool get open => _open;

  @override
  void initState() {
    super.initState();
    _deal();
    for (final drop in _drops) {
      drop.out.addListener(_arrive);
    }
  }

  @override
  void didUpdateWidget(ViewButton oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.way == widget.way) return;
    if (_picked == null && !_open) {
      _face = widget.way;
      _deal();
    }
  }

  @override
  void dispose() {
    _wait?.cancel();
    _hold.dispose();
    _seen.dispose();
    for (final drop in _drops) {
      drop.dispose();
    }
    super.dispose();
  }

  void _deal() {
    final others = [
      for (final way in CornerView.order.reversed)
        if (way != widget.way) way,
    ];
    for (final (i, drop) in _drops.indexed) {
      drop.way = others[i];
    }
  }

  void _arrive() {
    if (_open && !_still && !_named && _drops.every(_parted)) {
      _named = true;
      for (final drop in _drops) {
        drop.name.spring(1, UiSpring.slide, still: false);
      }
    }
    final picked = _picked;
    if (picked == null || picked.out.value > .5) return;
    _picked = null;
    setState(() => _face = picked.way);
  }

  bool _parted(_Drop drop) => drop.out.value >= DropSplit.parted;

  void _show() {
    if (_open) return;
    Haptics.open();
    _picked = null;
    setState(() {
      if (_drops.every((drop) => drop.out.value.abs() < .05)) {
        _face = widget.way;
        _deal();
      }
      _open = true;
    });
    widget.opened?.call(open: true, close: close);
    _spread();
  }

  void close() {
    if (!_open) return;
    setState(() => _open = false);
    _light(null);
    widget.opened?.call(open: false, close: close);
    _spread();
  }

  void _spread() {
    final to = _open ? 1.0 : 0.0;
    _named = false;
    if (_still) {
      for (final drop in _drops) {
        drop.out.value = 1;
        drop.name.value = 1;
      }
      unawaited(_open ? _seen.forward() : _seen.reverse());
      return;
    }
    _seen.value = 1;
    for (final (i, drop) in _drops.indexed) {
      drop.out.spring(
        to,
        _open ? (i == 0 ? UiSpring.slide : UiSpring.fold) : UiSpring.sheet,
        still: false,
      );
      if (!_open) drop.name.spring(0, UiSpring.lower, still: false);
    }
  }

  void _choose(_Drop drop) {
    if (!_open) return;
    final way = drop.way;
    Haptics.set();
    _picked = drop;
    if (_still) {
      _picked = null;
      _face = way;
    }
    close();
    widget.choose(way);
  }

  void _light(_Drop? next) {
    if (next == _under) return;
    _under = next;
    for (final drop in _drops) {
      drop.swell.spring(drop == next ? .18 : 0, UiSpring.touch, still: _still);
    }
  }

  _Drop? _at(Offset point) {
    if (!_open) return null;
    for (final drop in _drops) {
      final middle = DropSplit.middle(widget.home, _drops.indexOf(drop) + 1, 1);
      final near = (point.dy - middle.dy).abs() <= DropSplit.pitch / 2;
      if (near && point.dx > middle.dx - 40 && point.dx < middle.dx + 190) {
        return drop;
      }
    }
    return null;
  }

  bool _onHome(Offset point) =>
      (point - widget.home).distance <= DropSplit.pitch / 2;

  bool _holds(Offset point) => _onHome(point) || _at(point) != null;

  void _down(PointerDownEvent event) {
    if (_pointer != null) return;
    _pointer = event.pointer;
    _from = event.localPosition;
    _wasOpen = _open;
    _slid = false;
    if (_onHome(_from)) _hold.press(event, still: _still);
    _light(_at(_from));
    if (!_open) _wait = Timer(const Duration(milliseconds: 240), _held);
  }

  void _held() {
    if (_pointer == null || _open) return;
    _slid = true;
    _show();
  }

  void _move(PointerMoveEvent event) {
    if (event.pointer != _pointer) return;
    _hold.move(event, still: _still);
    final far = (event.localPosition - _from).distance;
    if (!_open && far > 9) _held();
    if (!_open) return;
    _slid |= far > 9;
    final next = _at(event.localPosition);
    if (next != null && next != _under) Haptics.selection();
    _light(next);
  }

  void _up(PointerUpEvent event) {
    if (event.pointer != _pointer) return;
    _finish(event);
    final at = event.localPosition;
    if (_at(at) case final drop?) return _choose(drop);
    if (_onHome(at)) {
      if (_wasOpen) return close();
      if (!_open) _show();
      return;
    }
    if (_slid) close();
  }

  void _finish(PointerEvent event) {
    _wait?.cancel();
    _pointer = null;
    _hold.release(event);
    if (event is PointerCancelEvent) _light(null);
  }

  bool _back(BuildContext context) =>
      Directionality.of(context) == TextDirection.rtl;

  List<GlassShape> _shapes(Map<ReadingWay, double> widths, bool toLeft) {
    final home = Rect.fromCircle(center: widget.home, radius: 22);
    final held = _hold.place(home);
    final shapes = [
      GlassShape(held, held.shortestSide / 2, body: _body(_average)),
    ];
    final moves = _open || _drops.any((drop) => drop.out.value > .01);
    if (!moves || _seen.value == 0) return shapes;
    for (final (i, drop) in _drops.indexed) {
      final box = _box(i, drop);
      shapes.add(
        GlassShape(
          box,
          box.shortestSide / 2,
          presence: _seen.value,
          body: _body(drop.out.value),
        ),
      );
    }
    for (final (i, drop) in _drops.indexed) {
      final named = drop.name.value;
      if (named <= .01) continue;
      final tag = DropSplit.label(
        _box(i, drop),
        widths[drop.way]!,
        named,
        toLeft: toLeft,
      );
      shapes.add(
        GlassShape(
          tag,
          tag.height / 2,
          presence: _seen.value * named.clamp(0, 1),
          body: 1,
        ),
      );
    }
    return shapes;
  }

  Rect _box(int i, _Drop drop) => DropSplit.drop(
    widget.home,
    i + 1,
    drop.out.value,
    speed: drop.out.isAnimating ? drop.out.velocity : 0,
    swell: drop.swell.value,
  );

  GlassShape _within(GlassShape shape, Rect room) => GlassShape(
    shape.box.shift(-room.topLeft),
    shape.radius,
    presence: shape.presence,
    frost: shape.frost,
    body: shape.body,
  );

  double get _average => (_drops[0].out.value + _drops[1].out.value) / 2;

  double _body(double out) =>
      const Interval(.05, .6).transform(out.clamp(0, 1)) * _seen.value;

  double _melt() =>
      _still ? 0 : DropSplit.melt(_average, named: _drops.first.name.value);

  static TextStyle _writing(BuildContext context) => type(
    15,
    weight: FontWeight.w500,
    color: Tones.of(context).ink,
    height: 1.2,
  );

  static TextScaler _scaler(BuildContext context) =>
      MediaQuery.textScalerOf(context).clamp(maxScaleFactor: 1.3);

  double _width(BuildContext context, String name) {
    final painter = TextPainter(
      text: TextSpan(text: name, style: _writing(context)),
      textDirection: Directionality.of(context),
      textScaler: _scaler(context),
      maxLines: 1,
    )..layout();
    final width = painter.width + 26;
    painter.dispose();
    return width;
  }

  @override
  Widget build(BuildContext context) {
    _still = MediaQuery.disableAnimationsOf(context);
    final words = context.words, toLeft = _back(context);
    final widths = {
      for (final way in ReadingWay.values)
        way: _width(context, way.named(words)),
    };
    final shown = GlassFade.of(context);
    final room = DropSplit.room(
      widget.home,
      widths.values.reduce(math.max),
      toLeft: toLeft,
    );
    return AnimatedBuilder(
      animation: _motion,
      builder: (context, _) {
        final busy =
            _open || _drops.any((d) => d.out.value.abs() > .002 && !_still);
        return Stack(
          fit: StackFit.expand,
          children: [
            if (_open)
              BlockSemantics(
                child: GestureDetector(
                  behavior: HitTestBehavior.opaque,
                  excludeFromSemantics: true,
                  onTap: close,
                ),
              ),
            Positioned.fromRect(
              rect: room,
              child: IgnorePointer(
                child: GlassPane(
                  apart: busy,
                  motion: _motion,
                  melt: _melt,
                  presence: () => shown,
                  shapes: (_) => [
                    for (final shape in _shapes(widths, toLeft))
                      _within(shape, room),
                  ],
                  child: const SizedBox.expand(),
                ),
              ),
            ),
            BesideGlass(_faces(context, words, widths, toLeft)),
          ],
        );
      },
    );
  }

  Widget _faces(
    BuildContext context,
    ReaderStrings words,
    Map<ReadingWay, double> widths,
    bool toLeft,
  ) => Reach(
    holds: _holds,
    child: Listener(
      behavior: HitTestBehavior.opaque,
      onPointerDown: _down,
      onPointerMove: _move,
      onPointerUp: _up,
      onPointerCancel: (event) {
        if (event.pointer == _pointer) _finish(event);
      },
      child: Stack(
        fit: StackFit.expand,
        children: [
          Positioned.fromRect(
            rect: _hold.place(Rect.fromCircle(center: widget.home, radius: 22)),
            child: _target(
              label: words.clientReadingMode,
              value: widget.way.named(words),
              run: _open ? close : _show,
              child: CornerSymbol(_face.mark),
            ),
          ),
          if (_open || _drops.any((drop) => drop.out.value > .2 && !_still))
            for (final (i, drop) in _drops.indexed)
              ..._drop(context, i, drop, words, widths, toLeft),
        ],
      ),
    ),
  );

  Iterable<Widget> _drop(
    BuildContext context,
    int i,
    _Drop drop,
    ReaderStrings words,
    Map<ReadingWay, double> widths,
    bool toLeft,
  ) {
    final box = _box(i, drop), named = drop.name.value;
    final seen = _still ? _seen.value : DropSplit.seen(drop.out.value);
    final name = drop.way.named(words);
    return [
      Positioned.fromRect(
        rect: DropSplit.label(box, widths[drop.way]!, named, toLeft: toLeft),
        child: Opacity(
          opacity:
              _seen.value * const Interval(.45, 1).transform(named.clamp(0, 1)),
          child: ExcludeSemantics(
            child: OverflowBox(
              minWidth: 0,
              minHeight: 0,
              maxWidth: double.infinity,
              maxHeight: double.infinity,
              child: Text(
                name,
                maxLines: 1,
                textScaler: _scaler(context),
                style: _writing(context),
              ),
            ),
          ),
        ),
      ),
      Positioned.fromRect(
        rect: box,
        child: Opacity(
          opacity: seen,
          child: _target(
            label: name,
            run: () => _choose(drop),
            child: Transform.scale(
              scale: .72 + .28 * seen,
              child: CornerSymbol(drop.way.mark),
            ),
          ),
        ),
      ),
    ];
  }

  Widget _target({
    required String label,
    required VoidCallback run,
    required Widget child,
    String? value,
  }) => Semantics(
    button: true,
    container: true,
    label: label,
    value: value,
    onTap: run,

    child: HeardFocus(
      child: RowRing(
        radius: 100,
        (focused) => FocusableActionDetector(
          onFocusChange: focused,
          actions: {
            ActivateIntent: CallbackAction<ActivateIntent>(
              onInvoke: (_) {
                run();
                return null;
              },
            ),
          },
          child: child,
        ),
      ),
    ),
  );
}
