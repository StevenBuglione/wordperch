import 'dart:math' as math;
import 'dart:ui';

import '../domain/glass_press.dart';
import 'held_card.dart';
import 'player_motion.dart';
import 'portrait_dock.dart';

abstract final class HeldShape {
  static const grown = .008, raised = 4.0;
  static const carry = 90.0, whole = 130.0;
  static const commit = 58.0;

  static Rect dock(Rect bar, double swell) {
    if (swell == 0) return bar;
    final touched = GlassPress.place(bar, lift: swell);
    final scale = 1 + grown * swell;
    return Rect.fromCenter(
      center: touched.center - Offset(0, raised * swell),
      width: touched.width * scale,
      height: touched.height * scale,
    );
  }

  static Rect card(Rect dock, Rect card, double open) =>
      Rect.lerp(dock, card, open)!;

  static double corner(Rect dock, double open) =>
      lerpDouble(dock.height / 2, HeldCardSize.corner, open.clamp(0, 1))!;

  static Rect jacket(
    Rect dock,
    Rect card,
    double open,
    double inset, {
    required bool rtl,
  }) {
    final scale = dock.height / PortraitDock.height;
    final small = Rect.fromLTWH(
      inset * scale,
      6.5 * scale,
      35 * .675 * scale,
      35 * scale,
    );
    Rect across(Rect part, Rect whole) => rtl
        ? Rect.fromLTWH(
            whole.right - part.right,
            whole.top + part.top,
            part.width,
            part.height,
          )
        : part.shift(whole.topLeft);
    return Rect.lerp(
      across(small, dock),
      across(HeldCardSize.jacket, card),
      open,
    )!;
  }

  static double carried(double pull) => (pull / carry).clamp(0.0, 1.0);

  static double finished(double pull) =>
      ((pull - carry) / (whole - carry)).clamp(0.0, 1.0);

  static ({Rect frame, double corner}) lifted(
    Rect card,
    Size screen,
    double pull,
  ) {
    final frame = DockOpening.lift(card, screen, pull);
    return (
      frame: frame,
      corner: lerpDouble(
        HeldCardSize.corner,
        math.min(frame.top * .22, 38),
        carried(pull),
      )!,
    );
  }
}
