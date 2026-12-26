import 'package:flutter/widgets.dart';

import '../../ui/adaptive.dart';

double settingsColumn(BuildContext context, double other) =>
    displayOf(context).roomy ? 792 : other;

class SettingsPane extends InheritedWidget {
  const SettingsPane({
    required this.clock,
    required this.beside,
    required this.top,
    required super.child,
    super.key,
  });
  final double clock;
  final bool beside;
  final Route<dynamic>? top;

  static SettingsPane? of(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<SettingsPane>();

  static bool startsAt(BuildContext context) {
    final pane = of(context), route = ModalRoute.of(context);
    if (pane == null || route == null) return false;
    return route.isFirst || pane.beside && route == pane.top;
  }

  @override
  bool updateShouldNotify(SettingsPane old) =>
      old.clock != clock || old.beside != beside || old.top != top;
}
