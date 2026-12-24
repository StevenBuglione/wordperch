import 'package:flutter/widgets.dart';

class StageManner extends InheritedWidget {
  const StageManner({this.opening, required super.child, super.key});
  final String? opening;

  static StageManner? _of(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<StageManner>();

  static String? openingOf(BuildContext context) => _of(context)?.opening;

  @override
  bool updateShouldNotify(StageManner old) => old.opening != opening;
}
