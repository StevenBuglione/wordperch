import 'package:material_ui/material_ui.dart';

import '../glass_surface.dart';
import '../typography.dart';
import 'recap.dart';

class StepBar extends StatelessWidget {
  const StepBar({
    required this.text,
    required this.label,
    required this.next,
    super.key,
  });
  final String text, label;
  final VoidCallback next;
  @override
  Widget build(BuildContext context) => GlassSurface(
    radius: 32,
    overArtwork: true,
    child: Padding(
      padding: const EdgeInsets.fromLTRB(20, 17, 20, 15),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        spacing: 14,
        children: [
          Reveal(
            text,
            key: ValueKey(text),
            style: type(17.5, height: 1.38, weight: FontWeight.w500),
          ),
          if (label.isNotEmpty) BigButton(label, next),
        ],
      ),
    ),
  );
}
