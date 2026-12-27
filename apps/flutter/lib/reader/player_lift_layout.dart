import 'dart:math' as math;
import 'dart:ui' show lerpDouble;

import 'package:flutter/widgets.dart';

import 'held_shape.dart' show HeldLift;
import 'listening_layout.dart';
import 'player_seat.dart';
import 'portrait_dock.dart';

enum LiftPart { controls, grip, jacket }

class PlayerLiftLayout extends MultiChildLayoutDelegate {
  PlayerLiftLayout({
    required this.layout,
    required this.screen,
    required this.insets,
    required this.playing,
    required this.question,
    required this.rtl,
    required this.spread,
    required this.expanded,
    required this.lift,
    this.held,
    required this.seat,
  });

  final HeldLift? held;
  final PlayerSeat seat;

  final ListeningMetrics layout;
  final Size screen;
  final EdgeInsets insets;
  final bool playing, question, rtl;
  final double spread, lift, expanded;

  void _beside(Size size) {
    final wide = screen.width - insets.horizontal;
    final cover = layout.cover(wide), apart = layout.gap(wide);
    final column = layout.controls(wide);
    final start = insets.left + (wide - cover - apart - column) / 2;
    final drift = (size.width - screen.width) / 2;
    final top = insets.top + layout.top(question);
    final middle = (top + screen.height - insets.bottom - layout.foot) / 2;
    double mirrored(double left, double width) =>
        rtl ? size.width - left - width : left;

    final bar = PlayerSeat.barOf(heard: seat.heard);
    final small = seat.within(const Offset(13, 6.5) & bar);
    final opened = seat.opened(layout) * (playing ? 1 : .91);
    final seated = Rect.fromCenter(
      center: Offset(start + cover / 2 + drift, middle),
      width: opened.width,
      height: opened.height,
    );
    final risen = Rect.lerp(small, seated, lift)!;
    final kept = (1 - expanded) * PlayerSeat.besideOf(heard: seat.heard);
    final left = math.max(
      lerpDouble(5, start + cover + apart + drift, expanded)!,
      risen.right + 12 - kept,
    );
    final width = math.min(
      lerpDouble(size.width - 10, column, expanded)!,
      size.width - 5 - left,
    );
    final controls = layoutChild(
      LiftPart.controls,
      BoxConstraints.tightFor(width: width),
    );
    positionChild(
      LiftPart.controls,
      Offset(mirrored(left, width), (middle - controls.height / 2) * lift),
    );

    final settled =
        Offset(mirrored(risen.left, risen.width), risen.top) & risen.size;
    final jacket = switch (held) {
      final held? => Rect.lerp(held.jacket, settled, held.carried)!,
      null => settled,
    };
    layoutChild(LiftPart.jacket, BoxConstraints.tight(jacket.size));
    positionChild(LiftPart.jacket, jacket.topLeft);
    layoutChild(LiftPart.grip, BoxConstraints.tight(_grip));
    positionChild(
      LiftPart.grip,
      Offset((size.width - _grip.width) / 2, 8 + (insets.top + 11.5) * lift),
    );
  }

  static const _grip = Size(60, 5);

  @override
  void performLayout(Size size) {
    if (layout.beside) return _beside(size);
    final room = size.height - PortraitDock.height;
    final edge = 5 + (layout.horizontal - 5) * expanded;
    final controlsWidth = math.min(
      455.0,
      math.max(0.0, size.width - insets.horizontal - 2 * edge),
    );
    final controls = layoutChild(
      LiftPart.controls,
      BoxConstraints.tightFor(width: controlsWidth),
    );
    final top = layout.top(question);
    final free =
        screen.height -
        insets.vertical -
        top -
        layout.height -
        layout.gapY -
        controls.height -
        layout.foot;
    final center = const Interval(
      .5,
      1,
      curve: Curves.easeInOut,
    ).transform(lift);
    final extra = math.max(0.0, free / 2) * center;
    final opened = seat.opened(layout);
    final peak = opened.height * (playing ? 1 : .91);
    final margin = (layout.height - peak) / 2 * lift;
    final bar = PlayerSeat.barOf(heard: seat.heard);
    final small = seat.within(
      Rect.fromLTWH(
        rtl ? size.width - 13 - bar.width : 13,
        6.5,
        bar.width,
        bar.height,
      ),
    );
    final y =
        small.top + (insets.top + top - small.top) * lift + margin + extra;
    final growth =
        (layout.largeType ? lift * (.6 + .4 * lift) : lift) *
        Curves.easeInOut.transform((room / 110).clamp(0, 1));
    final height = small.height + (peak - small.height) * growth;
    final own = small.width / small.height, full = opened.aspectRatio;
    final width = height * (own + (full - own) * spread);
    final left = small.left + ((size.width - width) / 2 - small.left) * spread;
    final baseline = y + height + layout.gapY + margin;
    final settled = Rect.fromLTWH(left, y, width, height);
    final jacket = switch (held) {
      final held? => Rect.lerp(held.jacket, settled, held.carried)!,
      null => settled,
    };
    layoutChild(LiftPart.jacket, BoxConstraints.tight(jacket.size));
    positionChild(LiftPart.jacket, jacket.topLeft);
    layoutChild(LiftPart.grip, BoxConstraints.tight(_grip));
    final gripY = 8 + (insets.top + 11.5) * lift;
    positionChild(
      LiftPart.grip,
      Offset((size.width - 60) / 2, math.min(gripY, y - 12)),
    );
    positionChild(
      LiftPart.controls,
      Offset((size.width - controls.width) / 2, math.min(room, baseline)),
    );
  }

  @override
  bool shouldRelayout(PlayerLiftLayout old) =>
      old.playing != playing ||
      old.question != question ||
      old.rtl != rtl ||
      old.layout != layout ||
      old.screen != screen ||
      old.insets != insets ||
      old.spread != spread ||
      old.expanded != expanded ||
      old.held != held ||
      old.seat != seat ||
      old.lift != lift;
}
