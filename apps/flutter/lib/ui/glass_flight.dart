import 'package:flutter/widgets.dart';

class GlassFlight extends InheritedWidget {
  const GlassFlight({required this.moving, required super.child, super.key});

  final bool moving;

  static bool of(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<GlassFlight>()?.moving ??
      false;

  @override
  bool updateShouldNotify(GlassFlight oldWidget) => moving != oldWidget.moving;
}
