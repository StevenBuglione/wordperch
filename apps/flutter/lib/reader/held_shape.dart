import 'dart:math' as math;
import 'dart:ui' show lerpDouble;

import 'package:flutter/widgets.dart';

import '../domain/glass_press.dart';
import 'held_card.dart';
import 'player_motion.dart';
import 'player_seat.dart';
import 'portrait_dock.dart';

typedef HeldLift = ({
  Rect frame,
  Rect jacket,
  double corner,
  double carried,
  double finished,
});

enum HeldGrowth {
  up,
  down;

  double get sign => this == up ? 1 : -1;

  Rect bar(Rect bar, Size card, Size screen) => bar.shift(
    Offset(
      (card.width - screen.width) / 2,
      this == up ? card.height - bar.bottom : -bar.top,
    ),
  );

  double rise(Size card, double bar, double head) =>
      this == up ? (head + bar) / 2 - card.height : (head - bar) / 2;

  double room(Rect bar, Size screen, EdgeInsets safe) => this == up
      ? bar.bottom - safe.top - 8
      : screen.height - bar.top - math.max(safe.bottom, 8) - 8;
}

abstract final class HeldShape {
  static const grown = .008, raised = 4.0;
  static const carry = 90.0, whole = 130.0;
  static const commit = 58.0;
  static const covered = Duration(milliseconds: 150);

  static Rect dock(Rect bar, double swell, [HeldGrowth grows = HeldGrowth.up]) {
    if (swell == 0) return bar;
    final touched = GlassPress.place(bar, lift: swell);
    final scale = 1 + grown * swell;
    return Rect.fromCenter(
      center: touched.center - Offset(0, raised * swell * grows.sign),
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
    required PlayerSeat seat,
  }) {
    final scale = dock.height / PortraitDock.height;
    final bar = PlayerSeat.barOf(heard: seat.heard);
    final small = Rect.fromLTWH(
      inset * scale,
      6.5 * scale,
      bar.width * scale,
      bar.height * scale,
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
      seat.within(across(small, dock)),
      seat.within(across(PlayerSeat.cardOf(heard: seat.heard), card)),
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

class HeldPlaced extends SingleChildLayoutDelegate {
  const HeldPlaced(Listenable motion, this.place) : super(relayout: motion);
  final Rect Function(Size size) place;

  @override
  BoxConstraints getConstraintsForChild(BoxConstraints constraints) =>
      BoxConstraints.tight(place(constraints.biggest).size);

  @override
  Offset getPositionForChild(Size size, Size childSize) => place(size).topLeft;

  @override
  bool shouldRelayout(HeldPlaced old) => true;
}
