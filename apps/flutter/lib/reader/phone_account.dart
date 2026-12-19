import 'package:flutter/widgets.dart';

class PhoneAccount extends InheritedWidget {
  const PhoneAccount({required this.button, required super.child, super.key});
  final Widget? button;
  static Widget? of(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<PhoneAccount>()?.button;
  @override
  bool updateShouldNotify(PhoneAccount oldWidget) => oldWidget.button != button;
}
