import 'package:material_ui/material_ui.dart';

import '../../ui/wp_glyph.dart';

class HeardMark extends StatelessWidget {
  const HeardMark(this.cover, {super.key});
  final double cover;

  static const _least = 40.0;

  static Widget over(double cover, Widget child, {required bool shown}) =>
      shown && cover >= _least
      ? Stack(
          fit: StackFit.expand,
          children: [
            child,
            PositionedDirectional(
              end: cover * .05,
              bottom: cover * .05,
              child: HeardMark(cover),
            ),
          ],
        )
      : child;

  @override
  Widget build(BuildContext context) {
    final size = (cover * .21).clamp(16.0, 46.0);
    return Container(
      width: size,
      height: size,
      alignment: Alignment.center,
      decoration: const BoxDecoration(
        color: Color(0xa6000000),
        shape: BoxShape.circle,
      ),
      child: WpGlyph(Icons.headphones, size: size * .6, color: Colors.white),
    );
  }
}
