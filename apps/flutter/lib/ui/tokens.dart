import 'package:flutter/physics.dart';

abstract final class UiMotion {
  static const focusScroll = 170;
  static const press = 140;
  static const pageTurn = 210;
  static const phone = [140, 180, 220, 260, 320, 420];
}

abstract final class UiScale {
  static const pressed = .96;
  static const focused = 1.055;
  static const hovered = 1.025;
}

abstract final class UiSize {
  static const bar = 62.0;
  static const foldedBar = 48.0;
  static const barGap = 8.0;
  static const iconButton = 44.0;
  static const action = 46.0;
  static const tvAction = 66.0;
  static const sheet = 604.0;
  static const tvSheet = 880.0;
}

abstract final class UiEdge {
  static const page = 20.0;
  static const group = 16.0;
}

enum PhoneText {
  page(34),
  title(28),
  heading(22),
  lead(20),
  body(17),
  second(15),
  note(13),
  tab(10);

  const PhoneText(this.size);
  final double size;
}

abstract final class UiCorner {
  static const small = 8.0;
  static const cell = 12.0;
  static const card = 18.0;
  static const group = 24.0;
  static const menu = 26.0;
  static const sheet = 32.0;
  static const fullSheet = 37.0;
  static const lifted = 20.0;
  static const floating = 40.0;
}

abstract final class UiSpring {
  static final fold = _spring(433, .25);
  static final turn = _spring(420, 0);
  static final slide = _spring(340, .18);
  static final press = _spring(240, 0);
  static final follow = _spring(120, 0);
  static final lower = _spring(260, 0);
  static final sheet = _spring(440, 0);
  static final unfold = _spring(350, 0);
  static const touch = SpringDescription(mass: 1, stiffness: 568, damping: 30);
  static const release = SpringDescription(
    mass: 1,
    stiffness: 247,
    damping: 11.8,
  );

  static const sway = SpringDescription(mass: 1, stiffness: 115, damping: 10.6);

  static SpringDescription _spring(int milliseconds, double bounce) =>
      SpringDescription.withDurationAndBounce(
        duration: Duration(milliseconds: milliseconds),
        bounce: bounce,
      );
}
