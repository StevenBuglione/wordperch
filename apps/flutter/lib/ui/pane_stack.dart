import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/gestures.dart';
import 'package:flutter/physics.dart';
import 'package:flutter/services.dart' show PredictiveBackEvent;
import 'package:material_ui/material_ui.dart';

import 'hand_speed.dart';
import 'swipe_rule.dart';
import 'tones.dart';

class Pane {
  const Pane(this.key, this.child, {this.parked = false});
  final LocalKey key;
  final Widget child;
  final bool parked;
}

class PaneStack extends StatefulWidget {
  const PaneStack(
    this.panes, {
    required this.leave,
    this.bleed = EdgeInsets.zero,
    this.left,
    this.enter,
    this.pulled,
    this.backs,
    super.key,
  });
  final VoidCallback? left, enter;
  final ValueChanged<double?>? pulled;
  final bool Function()? backs;
  final List<Pane> panes;
  final VoidCallback leave;
  final EdgeInsets bleed;

  @override
  State<PaneStack> createState() => _PaneStackState();
}

class _Layer {
  _Layer(this.pane, TickerProvider vsync, double start)
    : place = AnimationController.unbounded(vsync: vsync, value: start);
  Pane pane;
  final AnimationController place;
  final pieces = <Object, _SharedPieceState>{};
  final body = GlobalKey();
  bool leaving = false;
  double get cover => place.value.clamp(0.0, 1.0);
}

class _PaneStackState extends State<PaneStack>
    with TickerProviderStateMixin, WidgetsBindingObserver {
  static final _spring = SpringDescription.withDurationAndBounce(
    duration: const Duration(milliseconds: 440),
  );
  final layers = <_Layer>[];
  final flying = ValueNotifier<Set<Object>>(const {});
  double width = 1;
  bool still = false;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    for (final pane in widget.panes) {
      layers.add(_add(pane, pane.parked ? 0 : 1)..leaving = pane.parked);
    }
  }

  _Layer _add(Pane pane, double start) {
    final layer = _Layer(pane, this, start);
    layer.place.addListener(_moved);
    return layer;
  }

  @override
  void didUpdateWidget(PaneStack old) {
    super.didUpdateWidget(old);
    final wanted = {for (final pane in widget.panes) pane.key: pane};
    for (final layer in [...layers]) {
      final next = wanted.remove(layer.pane.key);
      if (next != null) {
        layer.pane = next;
        if (next.parked) {
          if (!layer.leaving) {
            layer.leaving = true;
            _settle(layer, 0);
          }
        } else if (layer.leaving) {
          layer.leaving = false;
          _settle(layer, 1);
        }
        continue;
      }
      if (layer.leaving) continue;
      layer.leaving = true;
      final at = layers.indexOf(layer);
      final hidden = layers.skip(at + 1).any((l) => l.place.value >= 1);
      if (hidden) {
        _drop(layer);
      } else {
        _settle(layer, 0);
      }
    }
    for (final pane in wanted.values) {
      final layer = _add(pane, 0)..leaving = pane.parked;
      final at = widget.panes.indexWhere((p) => p.key == pane.key);
      final above = widget.panes.skip(at + 1).map((p) => p.key).toSet();
      final spot = layers.indexWhere((l) => above.contains(l.pane.key));
      layers.insert(spot < 0 ? layers.length : spot, layer);
      if (pane.parked) continue;
      if (widget.panes.skip(at + 1).any((p) => !p.parked)) {
        layer.place.value = 1;
      } else {
        _settle(layer, 1);
      }
    }
  }

  void _drop(_Layer layer) {
    layers.remove(layer);
    WidgetsBinding.instance.addPostFrameCallback((_) => layer.place.dispose());
  }

  void _settle(_Layer layer, double to, [double speed = 0]) {
    final TickerFuture run;
    if (still) {
      run = layer.place.animateTo(
        to,
        duration: const Duration(milliseconds: 160),
      );
    } else {
      run = layer.place.animateWith(
        SpringSimulation(_spring, layer.place.value, to, speed, snapToEnd: true)
          ..tolerance = const Tolerance(distance: .0008, velocity: .01),
      );
    }
    unawaited(
      run.then((_) {
        if (!mounted) return;
        final gone = layer.leaving && to == 0;
        setState(() {
          if (gone && !layer.pane.parked) _drop(layer);
        });
        if (gone) widget.left?.call();
      }),
    );
  }

  void _moved() {
    final next = <Object>{};
    for (var i = 1; i < layers.length; i++) {
      final cover = layers[i].cover;
      if (cover <= 0 || cover >= 1 || still) continue;
      for (final MapEntry(key: tag, value: to) in layers[i].pieces.entries) {
        if (to.widget.lands && layers[i - 1].pieces.containsKey(tag)) {
          next.add(tag);
        }
      }
    }
    if (next.length != flying.value.length || !next.containsAll(flying.value)) {
      flying.value = next;
    }
  }

  _Layer get _top => layers.lastWhere(
    (l) => !l.pane.parked || l.place.value > 0,
    orElse: () => layers.first,
  );

  _Layer? get _parked =>
      layers.length > 1 && layers.last.pane.parked ? layers.last : null;

  void _pull(_Layer layer, DragUpdateDetails drag) =>
      _put(layer, layer.place.value - drag.primaryDelta! / width);

  void _put(_Layer layer, double place) {
    layer.place.value = place.clamp(0.0, 1.0);
    if (layer == layers.last) widget.pulled?.call(layer.place.value);
  }

  void _let(_Layer layer) {
    if (layer == layers.last) widget.pulled?.call(null);
  }

  void _arrive(_Layer layer, DragEndDetails end) {
    final speed = -(end.primaryVelocity ?? 0) / width;
    final comes = SwipeRule.goes(pulled: layer.place.value, speed: speed);
    if (comes && layer.pane.parked) {
      layer.leaving = false;
      _settle(layer, 1, speed);
      widget.enter?.call();
    } else {
      _settle(layer, 0, speed);
    }
    _let(layer);
  }

  void _release(_Layer layer, DragEndDetails end) {
    if (layer.pane.parked) return _arrive(layer, end);
    final speed = -(end.primaryVelocity ?? 0) / width;
    final leaves = SwipeRule.goes(pulled: 1 - layer.place.value, speed: -speed);
    if (!leaves || layer.leaving) {
      _settle(layer, layer.leaving && leaves ? 0 : 1, speed);
      if (layer.leaving && !leaves) layer.leaving = false;
      _let(layer);
      return;
    }
    _go(layer, speed);
  }

  void _go(_Layer layer, [double speed = 0]) {
    layer.leaving = true;
    _settle(layer, 0, speed);
    widget.leave();
    _let(layer);
  }

  _Layer? _backing;

  @override
  bool handleStartBackGesture(PredictiveBackEvent backEvent) {
    final route = ModalRoute.of(context), top = _top;
    if (backEvent.isButtonEvent ||
        route == null ||
        !route.isCurrent ||
        !TickerMode.valuesOf(context).enabled ||
        top == layers.first ||
        top.leaving ||
        top.pane.parked ||
        widget.backs?.call() != true) {
      return false;
    }
    _backing = top..place.stop();
    handleUpdateBackGestureProgress(backEvent);
    return true;
  }

  @override
  void handleUpdateBackGestureProgress(PredictiveBackEvent backEvent) {
    if (_backing case final layer? when layers.contains(layer)) {
      _put(layer, 1 - backEvent.progress);
    }
  }

  @override
  void handleCommitBackGesture() => _backed(_go);

  @override
  void handleCancelBackGesture() => _backed((layer) {
    _settle(layer, 1);
    _let(layer);
  });

  void _backed(void Function(_Layer layer) end) {
    final layer = _backing;
    _backing = null;
    if (mounted && layer != null && layers.contains(layer) && !layer.leaving) {
      end(layer);
    }
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    still = MediaQuery.disableAnimationsOf(context);
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    for (final layer in layers) {
      layer.place.dispose();
    }
    flying.dispose();
    super.dispose();
  }

  Widget _handle(_Layer layer) => RawGestureDetector(
    behavior: HitTestBehavior.translucent,
    gestures: {
      HorizontalDragGestureRecognizer:
          GestureRecognizerFactoryWithHandlers<HorizontalDragGestureRecognizer>(
            HorizontalDragGestureRecognizer.new,
            (drag) => drag
              ..velocityTrackerBuilder = handSpeed
              ..onStart = (_) {
                layer.place.stop();
              }
              ..onUpdate = ((move) => _pull(layer, move))
              ..onEnd = ((end) => _release(layer, end))
              ..onCancel = () {
                final at = layer.place.value;
                if (!layer.place.isAnimating && at > 0 && at < 1) {
                  _settle(layer, layer.leaving ? 0 : 1);
                }
                _let(layer);
              },
          ),
    },
  );

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) {
      width = math.max(1, box.maxWidth);
      final systems = SwipeRule.systemHasEdges(context);
      return Stack(
        fit: StackFit.expand,
        clipBehavior: Clip.none,
        children: [
          for (final (i, layer) in layers.indexed)
            KeyedSubtree(key: layer.pane.key, child: _paint(i, layer)),
          if (_top != layers.first && !systems)
            PositionedDirectional(
              start: 0,
              top: 0,
              bottom: 0,
              width: 30,
              child: _handle(_top),
            ),
          if (_parked case final layer? when widget.enter != null && !systems)
            PositionedDirectional(
              end: 0,
              top: 0,
              bottom: 0,
              width: 24,
              child: _handle(layer),
            ),
          for (var i = 1; i < layers.length; i++)
            _Flights(layers[i - 1], layers[i], flying),
        ],
      );
    },
  );

  Widget _paint(int i, _Layer layer) {
    final above = i + 1 < layers.length ? layers[i + 1] : null;
    final body = PaneScope._(
      layer,
      flying,
      child: KeyedSubtree(key: layer.body, child: layer.pane.child),
    );
    return AnimatedBuilder(
      animation: Listenable.merge([layer.place, ?above?.place]),
      child: body,
      builder: (context, child) {
        final under = above?.cover ?? 0;
        final resting = i == 0 ? 1.0 : layer.cover;
        final hidden = under >= 1 || i > 0 && layer.leaving && resting <= 0;
        final active = above == null ? !layer.leaving : above.leaving;
        final shade = under * (still ? 0 : .22);
        Widget pane = Stack(
          fit: StackFit.expand,
          clipBehavior: Clip.none,
          children: [
            if (i > 0 && resting < 1 && !still)
              Positioned(
                left: -26,
                width: 26,
                top: -widget.bleed.top,
                bottom: -widget.bleed.bottom,
                child: const IgnorePointer(
                  child: DecoratedBox(
                    decoration: BoxDecoration(
                      gradient: LinearGradient(
                        colors: [Color(0x00000000), Color(0x2e000000)],
                      ),
                    ),
                  ),
                ),
              ),
            if (still && resting < 1)
              Positioned(
                left: 0,
                right: 0,
                top: -widget.bleed.top,
                bottom: -widget.bleed.bottom,
                child: IgnorePointer(
                  child: ColoredBox(color: Tones.of(context).navigationCanvas),
                ),
              ),
            child!,
            if (shade > 0 && !hidden)
              Positioned(
                left: 0,
                right: 0,
                top: -widget.bleed.top,
                bottom: -widget.bleed.bottom,
                child: IgnorePointer(
                  child: ColoredBox(
                    color: Colors.black.withValues(alpha: shade),
                  ),
                ),
              ),
          ],
        );
        if (still) {
          pane = Opacity(opacity: resting, child: pane);
        } else {
          pane = Transform.translate(
            offset: Offset(width * ((1 - resting) - under * .3), 0),
            child: pane,
          );
        }
        return Offstage(
          offstage: hidden,
          child: TickerMode(
            enabled: !hidden,
            child: IgnorePointer(
              ignoring: !active,
              child: ExcludeFocus(
                excluding: !active,
                child: ExcludeSemantics(excluding: !active, child: pane),
              ),
            ),
          ),
        );
      },
    );
  }
}

class PaneScope extends InheritedWidget {
  const PaneScope._(this._layer, this._flying, {required super.child});
  final _Layer _layer;
  final ValueNotifier<Set<Object>> _flying;

  @override
  bool updateShouldNotify(PaneScope old) => old._layer != _layer;
}

typedef Flight =
    Widget Function(BuildContext context, double t, double from, double to);

class SharedPiece extends StatefulWidget {
  const SharedPiece(
    this.tag, {
    required this.child,
    this.flight,
    this.size = 0,
    this.lands = false,
    this.fades = false,
    super.key,
  });
  final double size;
  final bool lands, fades;
  final Object tag;
  final Flight? flight;
  final Widget child;

  @override
  State<SharedPiece> createState() => _SharedPieceState();
}

class _SharedPieceState extends State<SharedPiece> {
  PaneScope? scope;
  Rect? last;
  bool gone = false;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _forget();
    scope = context.dependOnInheritedWidgetOfExactType<PaneScope>();
    scope?._layer.pieces[widget.tag] = this;
  }

  @override
  void didUpdateWidget(SharedPiece old) {
    super.didUpdateWidget(old);
    if (old.tag == widget.tag) return;
    if (scope?._layer.pieces[old.tag] == this) {
      scope!._layer.pieces.remove(old.tag);
    }
    scope?._layer.pieces[widget.tag] = this;
  }

  @override
  void deactivate() {
    _forget();
    gone = true;
    super.deactivate();
  }

  @override
  void activate() {
    super.activate();
    gone = false;
    scope?._layer.pieces[widget.tag] = this;
  }

  void _forget() {
    if (scope?._layer.pieces[widget.tag] == this) {
      scope!._layer.pieces.remove(widget.tag);
    }
  }

  Rect? get place {
    if (!mounted || gone) return last;
    final box = context.findRenderObject();
    final pane = scope?._layer.body.currentContext?.findRenderObject();
    if (box is! RenderBox || pane == null || !box.attached || !box.hasSize) {
      return last;
    }
    return last = box.localToGlobal(Offset.zero, ancestor: pane) & box.size;
  }

  @override
  Widget build(BuildContext context) {
    final flying = scope?._flying;
    if (flying == null) return widget.child;
    return ValueListenableBuilder(
      valueListenable: flying,
      child: widget.child,
      builder: (context, tags, child) =>
          Opacity(opacity: tags.contains(widget.tag) ? 0 : 1, child: child),
    );
  }
}

Rect? _between(Rect? from, Rect? to, double t, {required bool fades}) {
  if (from == null || to == null) return null;
  final rise = fades ? (t < .4 ? 0.0 : 1.0) : 1 - math.pow(1 - t, 3).toDouble();
  final across = Rect.lerp(from, to, t)!;
  final center = Offset.lerp(from.center, to.center, rise)!;
  return Rect.fromCenter(
    center: Offset(across.center.dx, center.dy),
    width: across.width,
    height: across.height,
  );
}

class _Flights extends StatelessWidget {
  const _Flights(this.below, this.above, this.flying);
  final _Layer below, above;
  final ValueNotifier<Set<Object>> flying;

  @override
  Widget build(BuildContext context) => IgnorePointer(
    child: ExcludeSemantics(
      child: AnimatedBuilder(
        animation: Listenable.merge([above.place, flying]),
        builder: (context, _) {
          final t = above.cover;
          return Stack(
            clipBehavior: Clip.none,
            children: [
              for (final tag in flying.value)
                if ((below.pieces[tag], above.pieces[tag]) case (
                  final from?,
                  final to?,
                ))
                  if (_between(from.place, to.place, t, fades: to.widget.fades)
                      case final rect?)
                    Positioned.fromRect(
                      rect: rect,
                      child: Material(
                        type: MaterialType.transparency,
                        child:
                            (to.widget.flight ?? from.widget.flight)?.call(
                              context,
                              t,
                              from.widget.size,
                              to.widget.size,
                            ) ??
                            FittedBox(child: to.widget.child),
                      ),
                    ),
            ],
          );
        },
      ),
    ),
  );
}
