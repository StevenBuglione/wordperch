import 'package:flutter/widgets.dart';

class PhoneChrome extends InheritedWidget {
  const PhoneChrome({
    required this.button,
    required this.clearance,
    this.backgroundInsets = EdgeInsets.zero,
    required super.child,
    super.key,
  });
  final Widget? button;
  final double clearance;
  final EdgeInsets backgroundInsets;
  static EdgeInsets backgroundOf(BuildContext context) =>
      context
          .dependOnInheritedWidgetOfExactType<PhoneChrome>()
          ?.backgroundInsets ??
      EdgeInsets.zero;

  static Widget? accountOf(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<PhoneChrome>()?.button;

  static double clearanceOf(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<PhoneChrome>()?.clearance ?? 0;

  @override
  bool updateShouldNotify(PhoneChrome oldWidget) =>
      oldWidget.button != button ||
      oldWidget.clearance != clearance ||
      oldWidget.backgroundInsets != backgroundInsets;
}
