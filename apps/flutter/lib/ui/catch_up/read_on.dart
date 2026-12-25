import 'package:material_ui/material_ui.dart';

import '../glass_surface.dart';
import '../press.dart';
import '../tones.dart';
import '../typography.dart';

class ReadOnButton extends StatelessWidget {
  const ReadOnButton(this.label, this.run, {super.key});
  final String label;
  final VoidCallback run;

  static const height = 44.0;

  @override
  Widget build(BuildContext context) => Press(
    label,
    run,
    feel: true,
    GlassSurface(
      child: ConstrainedBox(
        constraints: const BoxConstraints(minHeight: height, minWidth: 128),
        child: Padding(
          padding: const EdgeInsets.symmetric(horizontal: 22, vertical: 8),
          child: Center(
            widthFactor: 1,
            heightFactor: 1,
            child: MediaQuery.withClampedTextScaling(
              maxScaleFactor: 1.5,
              child: Text(
                label,
                maxLines: 1,
                style: type(
                  17,
                  weight: FontWeight.w600,
                  color: Tones.of(context).ink,
                  tracking: -.3,
                  height: 1.2,
                ),
              ),
            ),
          ),
        ),
      ),
    ),
  );
}
