import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../data/reading_settings.dart';
import 'components.dart';
import 'corners/room.dart';
import 'device_style.dart';

bool pageMeetsEdges(BuildContext context) {
  final d = displayOf(context);
  return d.mobile && !d.short;
}

PageTurn pageTurnOf(BuildContext context, ReadingSettings look) {
  final d = displayOf(context);
  return d.couch ? PageTurn.slide : look.turnOn(phone: d.mobile);
}

bool pagesTurn(BuildContext context, ReadingSettings look) =>
    pageTurnOf(context, look) != PageTurn.scroll;

bool showPageProgress(BuildContext context) =>
    StyleScope.of(
      context,
    )?.settings.chrome.enabled('playerProgress', fallback: false) ??
    false;

double dockMargin(double safeBottom) => math.max(6, 16 - safeBottom);

double pageBottomInset(
  BuildContext context, {
  required bool paged,
  required double safeBottom,
}) {
  if (pageMeetsEdges(context)) {
    return CornerRoom.of(context).bottom - safeBottom;
  }
  return showPageProgress(context) ? 68 : 45;
}

class PageRoom extends InheritedWidget {
  const PageRoom({
    required this.top,
    required this.foot,
    required this.clear,
    required super.child,
    super.key,
  });

  factory PageRoom.behindBars(BuildContext context, {required Widget child}) {
    final corners = CornerRoom.of(context);
    final air = displayOf(context).roomy ? 22.0 : 0.0;
    return PageRoom(
      top: corners.top + air,
      foot: corners.bottom + air / 2,
      clear: corners.bottom,
      child: child,
    );
  }

  final double top, foot, clear;

  static PageRoom? of(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<PageRoom>();

  @override
  bool updateShouldNotify(PageRoom old) =>
      old.top != top || old.foot != foot || old.clear != clear;
}
