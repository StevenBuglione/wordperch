import 'dart:math' as math;
import 'dart:ui';

enum CoverCut { framed, whole, seated, own }

abstract final class CoverShape {
  static const unknown = 2 / 3;
  static const narrowest = .6, widest = .85;
  static const seat = .675;
  static const _same = .01;

  static double frame(double? shape, {double most = widest}) => math.min(
    (shape ?? unknown).clamp(narrowest, math.max(widest, most)),
    math.max(most, narrowest),
  );

  static bool fills(double? shape, double frame) =>
      shape == null || (shape - frame).abs() <= _same;

  static Size cut(
    CoverCut cut,
    double? shape,
    double height, {
    required double most,
  }) => switch (cut) {
    CoverCut.own => within(shape ?? unknown, Size(height * most, height)),
    CoverCut.seated => seated(shape, height, most: math.max(most, widest)),
    _ => whole(shape, height, most: most),
  };

  static Size whole(double? shape, double height, {double most = widest}) =>
      Size(height * frame(shape, most: most), height);

  static Size inside(double shape, Size room) => shape < room.aspectRatio
      ? Size(room.height * shape, room.height)
      : Size(room.width, room.width / shape);

  static bool record(double? shape) => shape != null && shape > widest;

  static Size standing(double? shape, Size room) => record(shape)
      ? inside(shape!, room)
      : whole(shape, room.height, most: room.aspectRatio);

  static Size seated(double? shape, double height, {double most = widest}) {
    final own = frame(shape, most: most);
    final width = height * math.min(own, seat);
    return Size(width, width / own);
  }

  static Size within(double? shape, Size room) =>
      fills(shape, room.aspectRatio) ? room : inside(shape!, room);

  static Rect inSeat(double? shape, Rect seat) {
    final size = seated(shape, seat.height);
    return Rect.fromCenter(
      center: seat.center,
      width: size.width,
      height: size.height,
    );
  }
}
