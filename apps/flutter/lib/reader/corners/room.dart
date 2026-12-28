import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../ui/foot_room.dart';

class CornerRoom {
  const CornerRoom(this.screen, this.safe);
  factory CornerRoom.of(BuildContext context) =>
      CornerRoom(MediaQuery.sizeOf(context), MediaQuery.viewPaddingOf(context));
  final Size screen;
  final EdgeInsets safe;

  static const size = 44.0;
  static const _above = 16.0, _round = 30.0;

  bool get _upright => screen.height > screen.width;
  double get _foot => FootRoom.over(
    safe.bottom,
    otherwise: safe.bottom > 0 && screen.shortestSide < 600 && _upright
        ? _round
        : _above,
  );
  double get _left => math.max(_above, safe.left);
  double get _right => math.max(_above, safe.right);
  double get _lowLeft => math.max(_foot, safe.left);
  double get _lowRight => math.max(_foot, safe.right);
  double get foot => _foot;
  double get _head => safe.top > 0 ? _firstLine : _above;
  double get _firstLine => safe.top < 62 ? safe.top + 3 : safe.top;

  Rect get close => Rect.fromLTWH(_left, _head, size, size);
  Rect get bookmark =>
      Rect.fromLTWH(screen.width - _right - size, _head, size, size);
  Rect get view =>
      Rect.fromLTWH(_lowLeft, screen.height - _foot - size, size, size);
  Rect get more => Rect.fromLTWH(
    screen.width - _lowRight - size,
    screen.height - _foot - size,
    size,
    size,
  );

  double get topMiddle => close.center.dy - 6;
  double get bottomMiddle => FootRoom.hasButtons(safe.bottom)
      ? view.center.dy
      : screen.height - (safe.bottom > 0 ? 41 : 38);
  double get middleWidth =>
      screen.width - 2 * (math.max(_lowLeft, _lowRight) + size + 12);

  double get topWidth =>
      screen.width - 2 * (math.max(_left, _right) + size + 10);

  double get top => close.bottom + 8;
  double get bottom => screen.height - view.top + 8;
}
