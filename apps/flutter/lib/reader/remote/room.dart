import 'dart:math' as math;

import 'package:flutter/widgets.dart';

import '../corners/room.dart';

class RemoteRoom {
  RemoteRoom(
    this.corners, {
    required this.lift,
    required bool turns,
    required bool paced,
    required bool pressed,
    required bool marked,
  }) {
    final width = corners.screen.width - 2 * _edge;
    final level = corners.screen.height < 500;
    final rounds = [turns, pressed, marked].where((there) => there).length;
    final parts = rounds + (paced ? 1 : 0);
    final fixed = rounds * CornerRoom.size + math.max(0, parts - 1) * gap;
    final beside = level ? _bring + gap : 0.0;
    final pace = paced
        ? (width - fixed - beside).clamp(_least, _most).toDouble()
        : 0.0;
    final row = fixed + pace;
    final foot = corners.view.top - lift;
    final top = level || parts == 0 ? foot : foot - gap - CornerRoom.size;
    var at = (corners.screen.width - row - (parts == 0 ? 0 : beside)) / 2;
    Rect next(bool there, [double wide = CornerRoom.size]) {
      if (!there) return Rect.zero;
      final box = Rect.fromLTWH(at, top, wide, CornerRoom.size);
      at += wide + gap;
      return box;
    }

    view = next(turns);
    speed = next(paced, pace);
    pad = next(pressed);
    mark = next(marked);
    bring = level && parts > 0
        ? Rect.fromLTWH(at, foot, _bring, CornerRoom.size)
        : Rect.fromLTWH(_edge, foot, width, CornerRoom.size);
    bottom = corners.screen.height - top + 14;
  }

  final CornerRoom corners;
  final double lift;
  late final Rect view, speed, pad, mark, bring;
  late final double bottom;

  static const gap = 12.0;
  static const _edge = 16.0, _least = 132.0, _most = 196.0, _bring = 216.0;
}
