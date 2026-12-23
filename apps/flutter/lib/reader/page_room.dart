import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import 'components.dart';
import 'device_style.dart';
import 'page_heading.dart';
import 'phone_reading_dock.dart';

bool pageMeetsEdges(BuildContext context) {
  final d = displayOf(context);
  return d.mobile && !d.short;
}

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
  if (paged && pageMeetsEdges(context)) {
    return PhoneReadingDock.heightWithProgress + dockMargin(safeBottom) + 12;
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
    final safe = MediaQuery.paddingOf(context);
    double inset({required bool paged}) =>
        safe.bottom +
        pageBottomInset(context, paged: paged, safeBottom: safe.bottom);
    return PageRoom(
      top: safe.top + pageHeadingHeight(context),
      foot: inset(paged: false),
      clear: inset(paged: true),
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
