import 'package:material_ui/material_ui.dart';

import '../../../domain/notebook_visuals/note_source.dart';
import '../../wp_glyph.dart';
import 'copy.dart';
import 'look.dart';

class NoteSourceLine extends StatelessWidget {
  const NoteSourceLine(this.label, {required this.look, super.key});
  final String label;
  final NotebookLook look;

  static String told(List<NoteSource> sources, NotebookCopy copy) =>
      switch (sources) {
        [] => '',
        [final one] => copy.source(one),
        _ => copy.sources(sources.length),
      };

  @override
  Widget build(BuildContext context) => Row(
    mainAxisSize: MainAxisSize.min,
    children: [
      Flexible(child: Text(label, style: look.small)),
      Padding(
        padding: const EdgeInsetsDirectional.only(start: 3),
        child: WpGlyph(Icons.chevron_right, size: 13, color: look.quiet),
      ),
    ],
  );
}
