import 'package:flutter/widgets.dart';

class PhoneChrome extends InheritedWidget {
  const PhoneChrome({
    required this.button,
    required this.clearance,
    required super.child,
    super.key,
  });
  final Widget? button;
  final double clearance;

  static Widget? accountOf(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<PhoneChrome>()?.button;

  static double clearanceOf(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<PhoneChrome>()?.clearance ?? 0;

  @override
  bool updateShouldNotify(PhoneChrome oldWidget) =>
      oldWidget.button != button || oldWidget.clearance != clearance;
}
