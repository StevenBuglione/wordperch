import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import '../notebook_index.dart';
import 'hold.dart';

class PinButton extends StatelessWidget {
  const PinButton(this.index, this.id, {required this.size, super.key});
  final NotebookIndex index;
  final String id;
  final double size;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: index,
    builder: (context, _) {
      final w = context.words, d = displayOf(context);
      if (!index.pins.known) {
        return ExcludeSemantics(
          child: SizedBox.square(
            dimension: size,
            child: Center(
              child: WpGlyph(
                Icons.bookmark_add_outlined,
                size: d.couch ? 28 : 20,
                color: Tones.of(context).ink.withValues(alpha: .30),
              ),
            ),
          ),
        );
      }
      final pinned = index.pins.ids.contains(id);
      return circle(
        pinned ? w.notesUnpin : w.notesPin,
        pinned ? Icons.bookmark : Icons.bookmark_add_outlined,
        () => unawaited(pinNote(context, index, id, pinned: !pinned)),
        primary: pinned && !d.mobile,
        tint: pinned && d.mobile ? GlassSurface.selection(context) : null,
        flat: d.mobile,
        size: size,
      );
    },
  );
}
