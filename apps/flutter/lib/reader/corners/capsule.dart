import 'package:material_ui/material_ui.dart';

import '../../kit.dart';

class QuietCapsule extends StatelessWidget {
  const QuietCapsule(this.label, {this.tap, this.name, super.key});
  final String label;
  final String? name;
  final VoidCallback? tap;

  static const height = 26.0, reach = 44.0;
  static const _day = Color(0xc73c3c43), _night = Color(0xe0ebebf5);

  static Color _ink(Tones tones) => switch (tones) {
    Tones.contrast => tones.ink,
    Tones.paper => _day,
    _ => _night,
  };

  @override
  Widget build(BuildContext context) {
    final ink = _ink(Tones.of(context));
    final face = GlassSurface(
      child: ConstrainedBox(
        constraints: const BoxConstraints(minHeight: height),
        child: Padding(
          padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 3),
          child: Center(
            widthFactor: 1,
            heightFactor: 1,
            child: MediaQuery.withClampedTextScaling(
              maxScaleFactor: 1.5,
              child: FittedBox(
                fit: BoxFit.scaleDown,
                child: Text(
                  label,
                  maxLines: 1,
                  style: type(13, color: ink, height: 1.2).copyWith(
                    fontFeatures: const [FontFeature.tabularFigures()],
                  ),
                ),
              ),
            ),
          ),
        ),
      ),
    );
    final run = tap;
    if (run == null) {
      return Semantics(
        label: name ?? label,
        excludeSemantics: true,
        child: face,
      );
    }
    return Press(
      name ?? label,
      run,
      ConstrainedBox(
        constraints: const BoxConstraints(minHeight: reach, minWidth: 64),
        child: Center(widthFactor: 1, heightFactor: 1, child: face),
      ),
      feel: true,
    );
  }
}
