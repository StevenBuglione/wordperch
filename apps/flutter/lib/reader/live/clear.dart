import 'package:flutter/foundation.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter/scheduler.dart';
import 'package:flutter/widgets.dart';

import '../../kit.dart';
import 'orb.dart';

class ClearRoom {
  ClearRoom._();
  static final shared = ClearRoom._();

  final _kept = <BuildContext>{};
  final _resting = ValueNotifier(false);

  ValueListenable<bool> get resting => _resting;

  void rests(bool now) {
    if (_resting.value == now) return;
    if (SchedulerBinding.instance.schedulerPhase == SchedulerPhase.idle) {
      _resting.value = now;
      return;
    }
    SchedulerBinding.instance.addPostFrameCallback((_) => _resting.value = now);
  }

  List<Rect> kept(RenderBox stage) => [
    for (final at in _open()) ?_bounds(at, stage),
  ];

  List<Rect> parts(RenderBox stage) => [
    for (final at in _open())
      ..._partsOf(at as Element, stage).ifEmpty(_bounds(at, stage)),
  ];

  Iterable<BuildContext> _open() =>
      _kept.where((at) => at.mounted && TickerMode.valuesOf(at).enabled);

  static Rect? _bounds(BuildContext at, RenderBox stage) {
    final box = at.findRenderObject();
    if (box is! RenderBox || !box.attached || !box.hasSize) return null;
    if (box.size.isEmpty) return null;
    return MatrixUtils.transformRect(
      box.getTransformTo(null),
      Offset.zero & box.size,
    ).shift(-stage.localToGlobal(Offset.zero));
  }

  static List<Rect> _partsOf(Element root, RenderBox stage) {
    final found = <Rect>[];
    void look(Element element) {
      final whole = switch (element.widget) {
        Press() || GlassSurface() || KeepWhole() || RichText() => true,
        _ => false,
      };
      if (!whole) return element.visitChildren(look);
      if (_bounds(element, stage) case final rect?) found.add(rect);
    }

    root.visitChildren(look);
    return found;
  }

  static Rect place(
    Rect wanted,
    Iterable<Rect> kept,
    Iterable<Rect> parts, {
    required double top,
    required double bottom,
    required double left,
    required double right,
  }) {
    const margin = (cornerReach - cornerOrb) / 2;
    final room = Rect.fromLTRB(left, top, right, bottom);
    final rising = wanted.center.dy > (top + bottom) / 2;
    return _slide(wanted, kept, top, bottom, rising: rising) ??
        _slide(wanted, kept, top, bottom, rising: !rising) ??
        _nearest(wanted, parts, room) ??
        _nearest(wanted.deflate(margin), parts, room)?.inflate(margin) ??
        wanted;
  }

  static Rect? _nearest(Rect wanted, Iterable<Rect> parts, Rect room) {
    final size = wanted.size;
    final across = {
      wanted.left,
      room.left,
      room.right - size.width,
      for (final part in parts) ...[part.right + 2, part.left - size.width - 2],
    };
    final down = {
      wanted.top,
      room.top,
      room.bottom - size.height,
      for (final part in parts) ...[
        part.bottom + 2,
        part.top - size.height - 2,
      ],
    };
    Rect? best;
    for (final left in across) {
      for (final top in down) {
        final spot = Offset(left, top) & size;
        final fits =
            spot.left >= room.left &&
            spot.right <= room.right &&
            spot.top >= room.top &&
            spot.bottom <= room.bottom;
        if (!fits || parts.any(spot.overlaps)) continue;
        if (best == null ||
            (spot.center - wanted.center).distance <
                (best.center - wanted.center).distance) {
          best = spot;
        }
      }
    }
    return best;
  }

  static Rect? _slide(
    Rect wanted,
    Iterable<Rect> kept,
    double top,
    double bottom, {
    required bool rising,
  }) {
    var spot = wanted;
    for (var tries = 0; tries <= kept.length; tries++) {
      if (spot.top < top || spot.bottom > bottom) return null;
      final met = kept.where(spot.overlaps);
      if (met.isEmpty) return spot;
      spot = Rect.fromLTWH(
        spot.left,
        rising
            ? met.map((rect) => rect.top).reduce((a, b) => a < b ? a : b) -
                  spot.height
            : met.map((rect) => rect.bottom).reduce((a, b) => a > b ? a : b),
        spot.width,
        spot.height,
      );
    }
    return null;
  }
}

extension on List<Rect> {
  List<Rect> ifEmpty(Rect? other) => isEmpty ? [?other] : this;
}

class KeepWhole extends StatelessWidget {
  const KeepWhole({required this.child, super.key});
  final Widget child;

  @override
  Widget build(BuildContext context) => child;
}

class KeepClear extends StatefulWidget {
  const KeepClear({required this.child, super.key});
  final Widget child;

  @override
  State<KeepClear> createState() => _KeepClearState();
}

class _KeepClearState extends State<KeepClear> {
  @override
  void initState() {
    super.initState();
    ClearRoom.shared._kept.add(context);
  }

  @override
  void dispose() {
    ClearRoom.shared._kept.remove(context);
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => widget.child;
}

class Measured extends SingleChildRenderObjectWidget {
  const Measured(this.height, {required Widget super.child, super.key});
  final ValueNotifier<double> height;

  @override
  RenderObject createRenderObject(BuildContext context) =>
      RenderMeasured(height);

  @override
  void updateRenderObject(BuildContext context, RenderMeasured renderObject) =>
      renderObject.height = height;
}

class RenderMeasured extends RenderProxyBox {
  RenderMeasured(this.height);
  ValueNotifier<double> height;

  @override
  void performLayout() {
    super.performLayout();
    if (size.height == height.value) return;
    SchedulerBinding.instance.addPostFrameCallback((_) {
      if (attached) height.value = size.height;
    });
  }
}
