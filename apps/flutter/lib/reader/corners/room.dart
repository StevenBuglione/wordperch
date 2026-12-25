import 'package:material_ui/material_ui.dart';

class CornerRoom {
  const CornerRoom(this.screen, this.safe);
  factory CornerRoom.of(BuildContext context) =>
      CornerRoom(MediaQuery.sizeOf(context), MediaQuery.viewPaddingOf(context));
  final Size screen;
  final EdgeInsets safe;

  static const size = 44.0;
  static const _above = 16.0, _round = 30.0;

  double get _foot =>
      safe.bottom > 0 && screen.shortestSide < 600 ? _round : _above;
  double get foot => _foot;
  double get _head => safe.top > 0 ? _firstLine : _above;
  double get _firstLine => safe.top < 62 ? safe.top + 3 : safe.top;

  Rect get close => Rect.fromLTWH(_above, _head, size, size);
  Rect get bookmark =>
      Rect.fromLTWH(screen.width - _above - size, _head, size, size);
  Rect get view =>
      Rect.fromLTWH(_foot, screen.height - _foot - size, size, size);
  Rect get more => Rect.fromLTWH(
    screen.width - _foot - size,
    screen.height - _foot - size,
    size,
    size,
  );

  double get topMiddle => close.center.dy - 6;
  double get bottomMiddle => screen.height - (safe.bottom > 0 ? 41 : 38);
  double get middleWidth => screen.width - 2 * (_foot + size + 12);

  double get topWidth => screen.width - 2 * (_above + size + 10);

  double get top => close.bottom + 8;
  double get bottom => screen.height - view.top + 8;
}
