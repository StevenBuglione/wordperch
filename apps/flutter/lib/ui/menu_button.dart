import 'package:material_ui/material_ui.dart';

import 'glass_menu.dart';
import 'press.dart';

class GlassMenuButton<T> extends StatelessWidget {
  const GlassMenuButton({
    required this.label,
    required this.items,
    required this.choose,
    required this.child,
    this.width = 268,
    this.origin = AlignmentDirectional.topEnd,
    super.key,
  });
  final String label;
  final List<GlassMenuItem<T>?> items;
  final ValueChanged<T> choose;
  final Widget child;
  final double width;
  final AlignmentDirectional origin;

  @override
  Widget build(BuildContext context) => Tooltip(
    message: label,
    excludeFromSemantics: true,
    child: Press(
      label,
      () async {
        final choice = await showGlassMenu<T>(
          context,
          dismiss: MaterialLocalizations.of(context).modalBarrierDismissLabel,
          items: items,
          width: width,
          origin: origin,
        );
        if (choice != null && context.mounted) choose(choice);
      },
      child,
      menu: true,
    ),
  );
}
