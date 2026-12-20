import 'dart:ui' as ui;

import 'package:flutter/material.dart';
import 'package:flutter/rendering.dart';

import '../data/reading_settings.dart';
import 'player_motion.dart';

class ReadingModeTransition extends StatefulWidget {
  const ReadingModeTransition({
    required this.mode,
    required this.enabled,
    required this.child,
    super.key,
  });

  final ReadingWay mode;
  final bool enabled;
  final Widget child;

  @override
  State<ReadingModeTransition> createState() => _ReadingModeTransition();
}

class _ReadingModeTransition extends State<ReadingModeTransition>
    with SingleTickerProviderStateMixin {
  final _surface = GlobalKey();
  late final _arrival = _motion.drive(
    CurveTween(curve: const Interval(.56, .90, curve: Curves.easeOut)),
  );
  late final _motion = AnimationController(vsync: this, value: 1)
    ..addStatusListener((status) {
      if (status == AnimationStatus.completed) _discard();
    });
  ui.Image? _previous;
  Size _size = Size.zero;
  bool _reduced = true, _leavingPlayer = false;

  void _discard() {
    _previous?.dispose();
    _previous = null;
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final size = MediaQuery.sizeOf(context);
    _reduced = MediaQuery.disableAnimationsOf(context);
    if (_size != size || _reduced) _discard();
    _size = size;
  }

  @override
  void didUpdateWidget(ReadingModeTransition oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (!widget.enabled || _reduced) {
      _discard();
      return;
    }
    if (!oldWidget.enabled || widget.mode == oldWidget.mode) return;
    _discard();
    final box = _surface.currentContext?.findRenderObject();
    if (box is! _ModeBoundary ||
        !box.attached ||
        !box.hasSize ||
        box.size != _size) {
      return;
    }
    _previous = box.lastFrame(
      View.of(context).devicePixelRatio.clamp(1.0, 1.5),
    );
    if (_previous == null) return;
    _leavingPlayer = oldWidget.mode == ReadingWay.listen;
    _motion.duration = Duration(
      milliseconds: _leavingPlayer
          ? 320
          : widget.mode == ReadingWay.listen
          ? 380
          : 220,
    );
    _motion.forward(from: 0);
  }

  @override
  void dispose() {
    _motion.dispose();
    _discard();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => AnimatedBuilder(
    animation: _motion,
    child: _LiveMode(
      key: _surface,
      child: ModeArrival(
        progress: widget.mode == ReadingWay.listen && _previous != null
            ? _arrival
            : null,
        child: widget.child,
      ),
    ),
    builder: (context, child) {
      final image = _previous;
      if (image == null) return child!;
      final still = IgnorePointer(
        child: RawImage(image: image, fit: BoxFit.fill),
      );
      final t = _motion.value;
      final opening = widget.mode == ReadingWay.listen;
      if (!opening && !_leavingPlayer) {
        return Stack(
          fit: StackFit.expand,
          children: [
            Opacity(
              opacity: const Interval(
                .40,
                1,
                curve: Curves.easeOut,
              ).transform(t),
              child: child!,
            ),
            Opacity(
              opacity:
                  1 -
                  const Interval(0, .40, curve: Curves.easeInOut).transform(t),
              child: still,
            ),
          ],
        );
      }
      final amount = opening
          ? PlayerMotion.opening.transform(t)
          : 1 - PlayerMotion.closing.transform(t);
      final dy =
          (1 - amount) *
          (_size.height - MediaQuery.paddingOf(context).bottom - 116);
      final inset = (1 - amount) * (_size.width - 320).clamp(0, 84) / 2;
      final frame = Rect.fromLTRB(inset, 0, _size.width - inset, _size.height);
      return Stack(
        fit: StackFit.expand,
        children: [
          opening ? still : child!,
          IgnorePointer(
            child: ColoredBox(
              color: Colors.black.withValues(alpha: .18 * amount),
            ),
          ),
          Transform.translate(
            offset: Offset(0, dy),
            child: ClipRRect(
              clipper: PlayerBounds(frame, (dy * .22).clamp(0.0, 36.0)),
              child: Opacity(
                opacity: const Interval(0, .36).transform(amount),
                child: opening ? child : still,
              ),
            ),
          ),
        ],
      );
    },
  );
}

class ModeArrival extends InheritedWidget {
  const ModeArrival({required this.progress, required super.child, super.key});

  final Animation<double>? progress;

  static Widget reveal(BuildContext context, Widget child) {
    final motion = context
        .dependOnInheritedWidgetOfExactType<ModeArrival>()
        ?.progress;
    if (motion == null) return child;
    return AnimatedBuilder(
      animation: motion,
      child: child,
      builder: (_, action) => motion.value == 0
          ? const SizedBox.shrink()
          : Opacity(opacity: motion.value, child: action),
    );
  }

  @override
  bool updateShouldNotify(ModeArrival oldWidget) =>
      progress != oldWidget.progress;
}

class _LiveMode extends SingleChildRenderObjectWidget {
  const _LiveMode({required super.child, super.key});

  @override
  RenderRepaintBoundary createRenderObject(BuildContext context) =>
      _ModeBoundary();
}

class _ModeBoundary extends RenderRepaintBoundary {
  ui.Image? lastFrame(double ratio) {
    final current = layer;
    if (current is! OffsetLayer || !current.attached || size.isEmpty) {
      return null;
    }
    return current.toImageSync(Offset.zero & size, pixelRatio: ratio);
  }
}
