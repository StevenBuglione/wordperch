import 'package:flutter/widgets.dart';

class PhoneChrome extends InheritedWidget {
  const PhoneChrome({
    required this.button,
    required this.clearance,
    this.homeActions,
    this.status = 0,
    this.backgroundInsets = EdgeInsets.zero,
    required super.child,
    super.key,
  });
  final Widget? button, homeActions;
  final double clearance, status;
  final EdgeInsets backgroundInsets;
  static EdgeInsets backgroundOf(BuildContext context) =>
      context
          .dependOnInheritedWidgetOfExactType<PhoneChrome>()
          ?.backgroundInsets ??
      EdgeInsets.zero;

  static double statusOf(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<PhoneChrome>()?.status ?? 0;

  static Widget? homeActionsOf(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<PhoneChrome>()?.homeActions;

  static Widget? accountOf(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<PhoneChrome>()?.button;

  static double clearanceOf(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<PhoneChrome>()?.clearance ?? 0;

  @override
  bool updateShouldNotify(PhoneChrome oldWidget) =>
      oldWidget.button != button ||
      oldWidget.homeActions != homeActions ||
      oldWidget.clearance != clearance ||
      oldWidget.status != status ||
      oldWidget.backgroundInsets != backgroundInsets;
}
