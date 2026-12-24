import 'package:flutter/widgets.dart';

class FullSheet extends InheritedWidget {
  const FullSheet({required super.child, super.key});

  static bool holds(BuildContext context) =>
      context.getInheritedWidgetOfExactType<FullSheet>() != null;

  @override
  bool updateShouldNotify(FullSheet old) => false;
}
