import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/widgets.dart';

import '../../data/menu_choice.dart';
import '../../data/offline/platform_store.dart';
import '../../ui/adaptive.dart';
import '../../ui/tokens.dart';

typedef HeldSeat =
    ({double start, double width}) Function(double width, double letters);

enum WideStep { upright, sideways, broad }

class WideRoom {
  const WideRoom(this.window);
  final double window;

  static const _sideways = 1000.0, _broad = 1400.0, _three = 1500.0;
  static const _menu = 252.0, inset = 10.0, talk = 392.0;
  static const _widest = 1560.0, columns = 900.0;

  static double menuWidth(BuildContext context) =>
      _menu * (MediaQuery.textScalerOf(context).scale(17) / 17).clamp(1, 1.4);

  WideStep get step => window >= _broad
      ? WideStep.broad
      : window >= _sideways
      ? WideStep.sideways
      : WideStep.upright;

  bool get besides => window >= _sideways;
  bool get menuStarts => window >= _broad;
  bool get spreadBesideTalk => window >= _three;

  static const _page = 510.0, _talkBelow = 300.0, _line = 15;

  static bool talks(Size window) =>
      WideRoom(window.width).besides || window.height - _page >= _talkBelow;

  static double below(double window) =>
      math.min((window * .46).roundToDouble(), window - _page);

  static double gutter(double page) => (page * .082).clamp(72, 132);

  static double measure(double page, int columns, String? margins) {
    final side = switch (margins) {
      'wide' => 1.5,
      'narrow' => .6,
      _ => 1.0,
    };
    if (columns == 1) {
      return (page - 2 * side * (page * .1).clamp(56, 110)).clamp(300, 640);
    }
    final outer = side * (page * .075).clamp(64, 120);
    return ((page - 2 * outer - gutter(page)) / 2).clamp(300, 590);
  }

  static bool readsInTwo(double page, String? margins, double letters) =>
      measure(page, 2, margins) >= _line * letters;

  static double edge(double width) => width >= 1000
      ? 56
      : width >= 760
      ? 44
      : 32;

  static double sideOf(BuildContext context) => displayOf(context).short
      ? UiEdge.page
      : side(MediaQuery.sizeOf(context).width);

  static double side(double width) {
    final edge = WideRoom.edge(width);
    final spare = (width - _widest) / 2;
    return spare > edge ? spare : edge;
  }
}

final wideMenu = MenuChoice();

bool menuOpen(BuildContext context) {
  final room = WideRoom(MediaQuery.sizeOf(context).width);
  return room.besides && (wideMenu.value ?? (room.menuStarts && !heldScreen()));
}

void foldMenu(BuildContext context) {
  final open = !menuOpen(context);
  if (platformStore() case final store?) {
    unawaited(wideMenu.choose(store, open: open));
  } else {
    wideMenu.value = open;
  }
}

void recallMenu() {
  if (platformStore() case final store?) unawaited(wideMenu.load(store));
}
