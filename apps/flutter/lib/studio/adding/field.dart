import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../front/pieces.dart';

class Field extends StatelessWidget {
  const Field(this.words, {this.hint, this.icon, this.lines = 1, super.key});
  final TextEditingController words;
  final String? hint;
  final IconData? icon;
  final int lines;

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    return TextField(
      controller: words,
      minLines: 1,
      maxLines: lines,
      cursorColor: GlassSurface.selection(context),
      style: type(17, color: tones.ink, tracking: -.35, optical: true),
      decoration: InputDecoration(
        filled: true,
        fillColor: tabFill(tones),
        hintText: hint,
        hintStyle: type(17, color: quiet(context), tracking: -.35),
        prefixIcon: icon == null
            ? null
            : Center(
                widthFactor: 1,
                heightFactor: 1,
                child: Padding(
                  padding: const EdgeInsetsDirectional.only(start: 14, end: 9),
                  child: WpGlyph(icon!, size: 19, color: quiet(context)),
                ),
              ),
        prefixIconConstraints: const BoxConstraints(),
        contentPadding: const EdgeInsets.symmetric(
          horizontal: 16,
          vertical: 15,
        ),
        border: OutlineInputBorder(
          borderRadius: BorderRadius.circular(16),
          borderSide: BorderSide.none,
        ),
      ),
    );
  }
}
