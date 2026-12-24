import 'package:material_ui/material_ui.dart';

import '../typography.dart';
import '../wp_glyph.dart';
import 'shell.dart';

enum SourceKind {
  book('From the book', Icons.menu_book_rounded, Color(0xffe9c9a0)),
  notes('From your notes', Icons.edit_note_rounded, Color(0xff9fc4ff)),
  outside('Outside source', Icons.public_rounded, Color(0xff8fe0b5)),
  guess('A guess', Icons.auto_awesome_rounded, Color(0xffd3b0ff));

  const SourceKind(this.label, this.icon, this.color);
  final String label;
  final IconData icon;
  final Color color;
  static SourceKind named(String? name) =>
      values.where((k) => k.name == name).firstOrNull ?? book;
}

class SourceMark extends StatelessWidget {
  const SourceMark(this.kind, {this.detail, super.key});
  final SourceKind kind;
  final String? detail;
  @override
  Widget build(BuildContext context) => Row(
    mainAxisSize: MainAxisSize.min,
    spacing: 6,
    children: [
      WpGlyph(kind.icon, size: 15, color: kind.color),
      Flexible(
        child: Text(
          detail == null ? kind.label : '${kind.label} · $detail',
          style: type(13, color: cardQuiet, height: 1.25),
        ),
      ),
    ],
  );
}
