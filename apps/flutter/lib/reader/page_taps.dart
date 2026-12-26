import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/gestures.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';

import '../domain/page_zones.dart';

class OwnTap extends StatelessWidget {
  const OwnTap(this.child, {super.key});
  final Widget child;

  static const _mark = #ownTap;

  static bool under(PointerEvent event) {
    final found = HitTestResult();
    RendererBinding.instance.hitTestInView(found, event.position, event.viewId);
    return found.path.any(
      (entry) => switch (entry.target) {
        RenderMetaData(metaData: _mark) => true,
        _ => false,
      },
    );
  }

  @override
  Widget build(BuildContext context) => MetaData(metaData: _mark, child: child);
}

class PageTaps extends StatefulWidget {
  const PageTaps({
    required this.mirrored,
    required this.moving,
    required this.turn,
    super.key,
  });
  final bool mirrored;
  final ValueGetter<bool> moving;
  final void Function({required bool next}) turn;

  @override
  State<PageTaps> createState() => _PageTapsState();
}

class _PageTapsState extends State<PageTaps> {
  Timer? _holding;
  bool _caught = false;

  PageZone _zone(Offset place) => PageZone.at(
    place.dx / MediaQuery.sizeOf(context).width,
    mirrored: widget.mirrored,
  );

  static const _edge = 56.0;

  bool _atEdge(Offset place) {
    final across = MediaQuery.sizeOf(context).width - place.dx;
    return math.min(place.dx, across) < _edge;
  }

  bool _allowed(PointerDownEvent event) {
    if (_zone(event.position) == PageZone.middle ||
        !_atEdge(event.position) && OwnTap.under(event)) {
      return false;
    }
    _holding?.cancel();
    _caught = false;
    if (widget.moving()) {
      _holding = Timer(const Duration(milliseconds: 150), () => _caught = true);
    }
    return true;
  }

  void _tapped(TapUpDetails tap) {
    _holding?.cancel();
    if (_caught) return;
    widget.turn(next: _zone(tap.globalPosition) == PageZone.next);
  }

  @override
  void dispose() {
    _holding?.cancel();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => RawGestureDetector(
    excludeFromSemantics: true,
    behavior: HitTestBehavior.translucent,
    gestures: {
      _ZoneTap: GestureRecognizerFactoryWithHandlers<_ZoneTap>(
        _ZoneTap.new,
        (tap) => tap
          ..allowed = _allowed
          ..onTapUp = _tapped,
      ),
    },
  );
}

class _ZoneTap extends TapGestureRecognizer {
  late bool Function(PointerDownEvent event) allowed;

  @override
  bool isPointerAllowed(PointerDownEvent event) =>
      super.isPointerAllowed(event) && allowed(event);
}
