import 'dart:math' as math;

import 'package:flutter/widgets.dart';

import '../domain/cover_shape.dart';
import 'held_card.dart';
import 'held_facts.dart';
import 'listening_layout.dart';
import 'portrait_dock.dart';

class PlayerSeat implements HeldPlace {
  const PlayerSeat(this.shape, {required this.heard});
  final double? shape;
  final bool heard;

  static const _square = 56.0;

  static Size barOf({required bool heard}) =>
      heard ? Size.square(PortraitDock.seat.height) : PortraitDock.seat;

  static double besideOf({required bool heard}) =>
      barOf(heard: heard).width + 18;

  static Rect cardOf({required bool heard}) => heard
      ? HeldCardSize.jacket.topLeft & const Size.square(_square)
      : HeldCardSize.jacket;

  @override
  Size get bar => barOf(heard: heard);
  @override
  Rect get card => cardOf(heard: heard);

  static Size room(ListeningMetrics layout) => Size(
    math.min(
      ListeningMetrics.column,
      math.min(layout.broadest, 1) * layout.height,
    ),
    layout.height,
  );

  @override
  Rect within(Rect slot) {
    if (!heard) return CoverShape.inSeat(shape, slot);
    final size = CoverShape.standing(shape, slot.size);
    return Rect.fromCenter(
      center: slot.center,
      width: size.width,
      height: size.height,
    );
  }

  Size opened(ListeningMetrics layout) => heard
      ? CoverShape.standing(shape, room(layout))
      : CoverShape.whole(shape, layout.height, most: layout.broadest);

  @override
  bool operator ==(Object other) =>
      other is PlayerSeat && other.shape == shape && other.heard == heard;

  @override
  int get hashCode => Object.hash(shape, heard);
}
