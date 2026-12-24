import 'package:material_ui/material_ui.dart';

import '../../ui/adaptive.dart';
import '../../ui/tones.dart';
import '../../ui/typography.dart';
import '../settings/route.dart' show preferenceBackground;
import 'palette.dart';

bool perchSignIn(BuildContext context) {
  final display = displayOf(context);
  return display.mobile && !display.couch;
}

PerchPalette perchPalette(BuildContext context) =>
    PerchPalette.of(dark: Tones.of(context) != Tones.paper);

Color perchSheet(BuildContext context) =>
    perchSignIn(context) && !perchPalette(context).dark
    ? perchPalette(context).ground
    : preferenceBackground(context, sheet: true);

Color perchQuiet(BuildContext context) => Tones.of(context) == Tones.contrast
    ? Tones.contrast.secondary
    : perchPalette(context).quiet;

InputDecoration perchFace(String label, Color quiet) => InputDecoration(
  hint: ExcludeSemantics(
    child: Text(
      label,
      maxLines: 1,
      overflow: TextOverflow.ellipsis,
      style: type(17, tracking: -.2, height: 1.3, color: quiet),
    ),
  ),
  isCollapsed: true,
  filled: false,
  border: InputBorder.none,
  enabledBorder: InputBorder.none,
  focusedBorder: InputBorder.none,
  disabledBorder: InputBorder.none,
  contentPadding: const EdgeInsets.symmetric(horizontal: 18, vertical: 16),
);

class PerchLook extends InheritedWidget {
  const PerchLook({required super.child, super.key});

  static bool on(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<PerchLook>() != null &&
      perchSignIn(context);

  static Color accent(BuildContext context) =>
      on(context) ? perchPalette(context).ink : Tones.of(context).accent;

  static Color quiet(BuildContext context) =>
      on(context) ? perchQuiet(context) : Tones.of(context).secondary;

  @override
  bool updateShouldNotify(PerchLook oldWidget) => false;
}

class FieldName extends StatelessWidget {
  const FieldName(this.label, this.field, {super.key});
  final String label;
  final Widget field;

  @override
  Widget build(BuildContext context) =>
      PerchLook.on(context) ? Semantics(label: label, child: field) : field;
}
