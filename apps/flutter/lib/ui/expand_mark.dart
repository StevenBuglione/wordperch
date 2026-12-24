import 'package:material_ui/material_ui.dart';

import 'motion.dart';
import 'wp_glyph.dart';

class ExpandMark extends StatelessWidget {
  const ExpandMark({super.key});

  @override
  Widget build(BuildContext context) {
    final tile = ExpansibleController.of(context);
    return ListenableBuilder(
      listenable: tile,
      builder: (context, mark) => AnimatedRotation(
        turns: tile.isExpanded ? .5 : 0,
        duration: motion(context, 280),
        curve: curve,
        child: mark,
      ),
      child: const WpGlyph(Icons.expand_more, size: 20),
    );
  }
}
