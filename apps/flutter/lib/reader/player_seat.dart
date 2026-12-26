import 'dart:math' as math;

import 'package:flutter/widgets.dart';

import '../domain/cover_shape.dart';
import 'held_card.dart';
import 'listening_layout.dart';
import 'portrait_dock.dart';

class PlayerSeat {
  const PlayerSeat(this.shape, {required this.heard});
  final double? shape;
  final bool heard;

  static const _square = 56.0;

  static Size barOf({required bool heard}) =>
      heard ? Size.square(PortraitDock.seat.height) : PortraitDock.seat;

  static Rect cardOf({required bool heard}) => heard
      ? HeldCardSize.jacket.topLeft & const Size.square(_square)
      : HeldCardSize.jacket;

  static double wordsOf({required bool heard}) =>
      cardOf(heard: heard).right + HeldCardSize.beside;

  static Size room(ListeningMetrics layout) => Size(
    math.min(
      ListeningMetrics.column,
      math.min(layout.broadest, 1) * layout.height,
    ),
    layout.height,
  );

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
