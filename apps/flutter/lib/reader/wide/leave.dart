import 'package:flutter/widgets.dart';

class LeaveTalk extends InheritedWidget {
  const LeaveTalk(this.leave, {required super.child, super.key});
  final VoidCallback leave;

  static VoidCallback? of(BuildContext context) =>
      context.getInheritedWidgetOfExactType<LeaveTalk>()?.leave;

  @override
  bool updateShouldNotify(LeaveTalk old) => false;
}
