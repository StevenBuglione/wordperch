import 'package:material_ui/material_ui.dart';

class AccessScope extends InheritedWidget {
  const AccessScope({
    required this.solid,
    required this.boldRing,
    required this.platformMotion,
    required super.child,
    super.key,
  });
  final bool solid, boldRing, platformMotion;
  static AccessScope? of(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<AccessScope>();
  static bool opaque(BuildContext context) => of(context)?.solid == true;
  @override
  bool updateShouldNotify(AccessScope old) =>
      old.solid != solid ||
      old.boldRing != boldRing ||
      old.platformMotion != platformMotion;
}
