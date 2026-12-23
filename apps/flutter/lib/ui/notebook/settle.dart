import 'dart:async';

import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';

class SettlePlaces {
  final _tops = <Object, double>{};
  int _turn = 0, _holds = 0;
  bool _quiet = false;

  void stir({bool quiet = false}) {
    _turn++;
    _quiet = quiet;
  }

  void hold() => _holds++;
}

class Settle extends StatefulWidget {
  const Settle(this.places, this.id, {required this.child, super.key});
  final SettlePlaces places;
  final Object id;
  final Widget child;

  @override
  State<Settle> createState() => _SettleState();
}

class _SettleState extends State<Settle> with SingleTickerProviderStateMixin {
  late final AnimationController glide = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 420),
    value: 1,
  );
  bool still = false;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    still = MediaQuery.disableAnimationsOf(context);
  }

  @override
  void dispose() {
    glide.dispose();
    super.dispose();
  }

  void go() {
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) unawaited(glide.forward(from: 0));
    });
    WidgetsBinding.instance.ensureVisualUpdate();
  }

  @override
  Widget build(BuildContext context) => _SettleBox(
    widget.places,
    widget.id,
    glide,
    go,
    still: still,
    child: widget.child,
  );
}

class _SettleBox extends SingleChildRenderObjectWidget {
  const _SettleBox(
    this.places,
    this.id,
    this.glide,
    this.go, {
    required this.still,
    required super.child,
  });
  final SettlePlaces places;
  final Object id;
  final AnimationController glide;
  final VoidCallback go;
  final bool still;

  @override
  RenderObject createRenderObject(BuildContext context) =>
      _RenderSettle(places, id, glide, go, still: still);

  @override
  void updateRenderObject(BuildContext context, _RenderSettle box) => box
    ..places = places
    ..id = id
    ..go = go
    ..still = still;
}

class _RenderSettle extends RenderProxyBox {
  _RenderSettle(
    this.places,
    this.id,
    this.glide,
    this.go, {
    required this.still,
  }) : _seen = places._turn;

  SettlePlaces places;
  Object id;
  final AnimationController glide;
  VoidCallback go;
  bool still;
  int _seen;
  late int _held = places._holds;
  double _shift = 0;
  bool _waiting = false;

  static const _ease = Cubic(.3, .9, .25, 1);

  double get _left => _waiting ? 1 : 1 - _ease.transform(glide.value);

  double? get _top {
    RenderObject? at = this;
    while (at != null) {
      final data = at.parentData;
      if (data is SliverMultiBoxAdaptorParentData) return data.layoutOffset;
      at = at.parent;
    }
    return null;
  }

  @override
  void attach(PipelineOwner owner) {
    super.attach(owner);
    glide.addListener(markNeedsPaint);
  }

  @override
  void detach() {
    glide.removeListener(markNeedsPaint);
    super.detach();
  }

  @override
  void paint(PaintingContext context, Offset offset) {
    final top = _top;
    if (_held != places._holds) {
      _held = places._holds;
      _shift = 0;
    }
    if (top != null) {
      final last = places._tops[id];
      if (_seen != places._turn && last != null && !still) {
        final moved = last - top;
        if (moved.abs() > 1 && !places._quiet) {
          _shift = (moved + _shift * _left).clamp(-900.0, 900.0);
          _waiting = true;
          go();
          glide.addStatusListener(_started);
        }
      }
      _seen = places._turn;
      places._tops[id] = top;
    }
    final left = _left;
    super.paint(
      context,
      left == 0 || _shift == 0 ? offset : offset.translate(0, _shift * left),
    );
  }

  void _started(AnimationStatus status) {
    glide.removeStatusListener(_started);
    _waiting = false;
    markNeedsPaint();
  }
}
