import 'package:material_ui/material_ui.dart';

import 'glass_surface.dart';
import 'menu_look.dart';
import 'typography.dart';

class MenuNote extends StatelessWidget {
  const MenuNote(this.words, {super.key});
  final String words;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsetsDirectional.fromSTEB(
      MenuLook.bare,
      2,
      MenuLook.end,
      8,
    ),
    child: text(
      words,
      MenuLook.small,
      height: 1.3,
      color: GlassSurface.quiet(context, MenuLook.of(context).tone.secondary),
    ),
  );
}
