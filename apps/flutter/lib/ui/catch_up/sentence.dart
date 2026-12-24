import 'package:material_ui/material_ui.dart';

import '../glass_surface.dart';
import '../tokens.dart';
import '../tones.dart';
import '../typography.dart';

class CatchUpSentence extends StatelessWidget {
  const CatchUpSentence(this.words, {super.key});
  final String words;

  static const _large = 1.3;

  String get _held => words.replaceAllMapped(
    RegExp(r'\b(\p{L}{1,3}\.) (?=\p{Lu})', unicode: true),
    (found) => '${found[1]}\u00a0',
  );

  @override
  Widget build(BuildContext context) {
    final style = type(
      13,
      weight: FontWeight.w500,
      color: Tones.of(context).ink,
      tracking: -.2,
      height: 1.22,
    );
    return GlassSurface(
      radius: UiCorner.lifted,
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 6),
        child: MediaQuery.withClampedTextScaling(
          maxScaleFactor: _large,
          child: Text(
            _held,
            textAlign: TextAlign.center,
            textWidthBasis: TextWidthBasis.longestLine,
            style: style,
          ),
        ),
      ),
    );
  }
}
