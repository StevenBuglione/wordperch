import 'dart:math' as math;

import 'package:flutter/widgets.dart';

import '../domain/cover_shape.dart';
import 'held_shape.dart' show HeldLift;
import 'listening_layout.dart';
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
    this.shape,
  });

  final HeldLift? held;
  final double? shape;

  final ListeningMetrics layout;
  final Size screen;
  final EdgeInsets insets;
  final bool playing, question, rtl;
  final double spread, lift, expanded;

  @override
  void performLayout(Size size) {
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
        controls.height;
    final center = const Interval(
      .5,
      1,
      curve: Curves.easeInOut,
    ).transform(lift);
    final extra = math.max(0.0, free / 2) * center;
    final peak = layout.height * (playing ? 1 : .91);
    final margin = (layout.height - peak) / 2 * lift;
    final own = CoverShape.frame(shape);
    final small = CoverShape.inSeat(
      shape,
      Rect.fromLTWH(
        rtl ? size.width - 13 - PortraitDock.seat.width : 13,
        6.5,
        PortraitDock.seat.width,
        PortraitDock.seat.height,
      ),
    );
    final y =
        small.top + (insets.top + top - small.top) * lift + margin + extra;
    final growth = layout.largeType ? lift * (.6 + .4 * lift) : lift;
    final height = small.height + (peak - small.height) * growth;
    final full = CoverShape.frame(shape, most: layout.broadest);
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
    layoutChild(LiftPart.grip, BoxConstraints.tight(const Size(60, 5)));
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
      old.shape != shape ||
      old.lift != lift;
}
