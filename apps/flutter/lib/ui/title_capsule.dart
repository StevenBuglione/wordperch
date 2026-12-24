import 'package:material_ui/material_ui.dart';

import 'glass_surface.dart';
import 'tokens.dart';
import 'typography.dart';

class TitleCapsule extends StatelessWidget {
  const TitleCapsule(this.title, {this.shrinks = false, super.key});
  final String title;
  final bool shrinks;

  Widget get _words => BarTitle(
    text(title, 17, weight: FontWeight.w600, lines: 1, optical: true),
  );

  @override
  Widget build(BuildContext context) => GlassSurface(
    child: SizedBox(
      height: UiSize.iconButton,
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 16),
        child: Align(
          widthFactor: 1,
          child: shrinks
              ? FittedBox(fit: BoxFit.scaleDown, child: _words)
              : _words,
        ),
      ),
    ),
  );
}
