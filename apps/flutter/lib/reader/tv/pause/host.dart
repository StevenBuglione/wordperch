import 'package:material_ui/material_ui.dart';

import '../../tv_controls.dart';
import '../desk.dart';
import 'desk.dart';

class PauseHost extends InheritedWidget {
  const PauseHost(
    this.desk,
    this.tv,
    this.acts, {
    required super.child,
    super.key,
  });
  final PauseDesk desk;
  final TvControls tv;
  final TvActs acts;

  static PauseHost? of(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<PauseHost>();

  @override
  bool updateShouldNotify(PauseHost old) =>
      old.desk != desk || old.tv != tv || old.acts != acts;
}
