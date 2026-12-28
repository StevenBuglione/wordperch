import 'package:flutter/gestures.dart';
import 'package:flutter/widgets.dart';

class HandSpeed extends VelocityTracker {
  HandSpeed.withKind(super.kind) : super.withKind();

  static const lately = Duration(milliseconds: 60);
  static const _most = 3.0;

  final _path = <(Duration, Offset)>[];

  @override
  void addPosition(Duration time, Offset position) {
    super.addPosition(time, position);
    _path
      ..removeWhere((step) => time - step.$1 > lately)
      ..add((time, position));
  }

  @override
  VelocityEstimate? getVelocityEstimate() {
    final guess = super.getVelocityEstimate();
    if (guess == null || _path.isEmpty) return guess;
    final (from, start) = _path.first;
    final (to, end) = _path.last;
    final time = (to - from).inMicroseconds / Duration.microsecondsPerSecond;
    if (time <= 0) return guess;
    final moved = (end - start) / time;
    return VelocityEstimate(
      pixelsPerSecond: Offset(
        _borne(guess.pixelsPerSecond.dx, moved.dx),
        _borne(guess.pixelsPerSecond.dy, moved.dy),
      ),
      confidence: guess.confidence,
      duration: guess.duration,
      offset: guess.offset,
    );
  }

  static double _borne(double guess, double moved) => guess * moved <= 0
      ? 0
      : guess.clamp(-moved.abs() * _most, moved.abs() * _most);
}

class HandDetector extends GestureDetector {
  HandDetector({
    super.key,
    super.child,
    super.behavior,
    super.excludeFromSemantics,
    super.dragStartBehavior,
    super.supportedDevices,
    super.onTap,
    super.onTapDown,
    super.onTapUp,
    super.onTapCancel,
    super.onDoubleTap,
    super.onLongPress,
    super.onVerticalDragDown,
    super.onVerticalDragStart,
    super.onVerticalDragUpdate,
    super.onVerticalDragEnd,
    super.onVerticalDragCancel,
    super.onHorizontalDragDown,
    super.onHorizontalDragStart,
    super.onHorizontalDragUpdate,
    super.onHorizontalDragEnd,
    super.onHorizontalDragCancel,
    super.onPanDown,
    super.onPanStart,
    super.onPanUpdate,
    super.onPanEnd,
    super.onPanCancel,
  });

  @override
  Widget build(BuildContext context) {
    final plain = super.build(context) as RawGestureDetector;
    return RawGestureDetector(
      behavior: plain.behavior,
      excludeFromSemantics: plain.excludeFromSemantics,
      gestures: {
        for (final MapEntry(:key, :value) in plain.gestures.entries)
          key: switch (value) {
            GestureRecognizerFactory<VerticalDragGestureRecognizer>() =>
              _felt<VerticalDragGestureRecognizer>(value),
            GestureRecognizerFactory<HorizontalDragGestureRecognizer>() =>
              _felt<HorizontalDragGestureRecognizer>(value),
            GestureRecognizerFactory<PanGestureRecognizer>() =>
              _felt<PanGestureRecognizer>(value),
            _ => value,
          },
      },
      child: plain.child,
    );
  }

  static GestureRecognizerFactory _felt<T extends DragGestureRecognizer>(
    GestureRecognizerFactory<T> plain,
  ) => GestureRecognizerFactoryWithHandlers<T>(plain.constructor, (gesture) {
    plain.initializer(gesture);
    gesture.velocityTrackerBuilder = handSpeed;
  });
}

VelocityTracker handSpeed(PointerEvent event) => HandSpeed.withKind(event.kind);
