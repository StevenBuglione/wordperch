import 'package:flutter/rendering.dart';
import 'package:flutter/scheduler.dart';
import 'package:flutter/widgets.dart';

import 'ground.dart';

abstract interface class GroundWatcher {
  void look(GroundView view, Duration now);
}

class GroundView {
  static const every = Duration(milliseconds: 40);

  static bool due(Duration? last, Duration now) {
    if (last == null || now < last || now - last >= every) return true;
    SchedulerBinding.instance.scheduleFrame();
    return false;
  }

  final _sheet = GlobalKey();
  final _watchers = <GroundWatcher>{};

  void add(GroundWatcher watcher) => _watchers.add(watcher);
  void remove(GroundWatcher watcher) => _watchers.remove(watcher);

  RenderBox? get box => switch (_sheet.currentContext?.findRenderObject()) {
    final RenderBox box when box.attached && box.hasSize => box,
    _ => null,
  };

  void _look(Duration now) {
    for (final watcher in _watchers.toList()) {
      watcher.look(this, now);
    }
  }

  double? lightAt<T extends Ground>(Offset spot) {
    final sheet = box;
    return sheet is _RenderSheet
        ? sheet.read<T, double>(spot, (ground, at) => ground.lightAt(at))
        : null;
  }

  Color? colorAt(Offset spot) {
    final sheet = box;
    return sheet is _RenderSheet
        ? sheet.read<Ground, Color>(
            spot,
            (ground, _) => ground is PlainGround ? ground.color : null,
          )
        : null;
  }

  ({double page, double seen})? greyUnder(Rect area) {
    final seen = box;
    if (seen is! _RenderSheet) return null;
    final part = area.intersect(Offset.zero & seen.size);
    if (part.width <= 0 || part.height <= 0) return null;
    final across = (part.width / 18).round().clamp(3, 20);
    final down = (part.height / 18).round().clamp(3, 7);
    var total = 0.0, veiled = 0.0, count = 0;
    for (var x = 0; x < across; x++) {
      for (var y = 0; y < down; y++) {
        final spot = Offset(
          part.left + part.width * (x + (y.isEven ? .3 : .7)) / across,
          part.top + part.height * (y + .5) / down,
        );
        final grey = seen.read<Ground, double>(
          spot,
          (ground, at) => ground.greyAt(at),
        );
        if (grey == null) continue;
        total += grey;
        veiled +=
            seen.read<Veil, double>(spot, (veil, at) => veil.over(grey, at)) ??
            grey;
        count++;
      }
    }
    return count == 0 ? null : (page: total / count, seen: veiled / count);
  }
}

class GroundSheet extends StatefulWidget {
  const GroundSheet({required this.child, super.key});
  final Widget child;

  static GroundView? of(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<_Sheet>()?.view;

  @override
  State<GroundSheet> createState() => _GroundSheetState();
}

class _GroundSheetState extends State<GroundSheet> {
  final view = GroundView();

  @override
  void initState() {
    super.initState();
    _follow();
  }

  void _follow() => SchedulerBinding.instance.addPostFrameCallback((now) {
    if (!mounted) return;
    view._look(now);
    _follow();
  });

  @override
  Widget build(BuildContext context) => _Sheet(
    view,
    child: _Paper(key: view._sheet, child: widget.child),
  );
}

class _Sheet extends InheritedWidget {
  const _Sheet(this.view, {required super.child});
  final GroundView view;

  @override
  bool updateShouldNotify(_Sheet old) => old.view != view;
}

class _Paper extends SingleChildRenderObjectWidget {
  const _Paper({super.key, super.child});

  @override
  RenderObject createRenderObject(BuildContext context) => _RenderSheet();
}

class _RenderSheet extends RenderRepaintBoundary {
  V? read<T extends Ground, V extends Object>(
    Offset spot,
    V? Function(T ground, Offset at) of,
  ) {
    final painted = layer;
    if (painted is! OffsetLayer) return null;
    for (final found
        in painted.findAllAnnotations<T>(spot + painted.offset).entries) {
      final value = of(found.annotation, found.localPosition);
      if (value != null) return value;
    }
    return null;
  }
}

class Groundless extends SingleChildRenderObjectWidget {
  const Groundless({required super.child, super.key});

  @override
  RenderObject createRenderObject(BuildContext context) => _RenderGroundless();
}

class _RenderGroundless extends RenderProxyBox {
  @override
  bool get alwaysNeedsCompositing => child != null;

  @override
  void paint(PaintingContext context, Offset offset) {
    if (child == null) return;
    layer ??= _GroundlessLayer();
    context.pushLayer(layer!, super.paint, offset);
  }
}

class _GroundlessLayer extends ContainerLayer {
  @override
  bool findAnnotations<S extends Object>(
    AnnotationResult<S> result,
    Offset localPosition, {
    required bool onlyFirst,
  }) =>
      S != Ground &&
      super.findAnnotations<S>(result, localPosition, onlyFirst: onlyFirst);
}
