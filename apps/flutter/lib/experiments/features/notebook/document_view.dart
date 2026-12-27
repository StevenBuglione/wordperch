import 'package:appflowy_editor/appflowy_editor.dart' as af;
import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';

import '../../../kit.dart';
import '../../../presets.dart';
import '../../../ui/editor/editor_codec.dart';
import '../../../ui/editor/manuscript_view.dart';
import '../../../ui/editor/paper.dart' show BlockKind;
import '../../../ui/wp_glyph.dart';
import '../../app/navigation.dart';
import '../../books.dart';
import '../../catalog/jacket.dart';
import 'reading_blocks.dart';

class DocumentView extends StatefulWidget {
  const DocumentView(
    this.note,
    this.d,
    this.select,
    this.insert, {
    super.key,
    required this.large,
    this.showRelated = true,
    required this.focus,
    required this.jump,
  });
  final Note note;
  final Display d;
  final bool large, showRelated;
  final ValueChanged<Note> select;
  final VoidCallback insert;
  final FocusNode focus;
  final ValueNotifier<int> jump;
  @override
  State<DocumentView> createState() => _DocumentView();
}

class _DocumentView extends State<DocumentView> {
  Note get note => widget.note;
  late final buffer = note.manuscript;
  late final scroll = af.EditorScrollController(editorState: buffer.state);
  @override
  void initState() {
    super.initState();
    widget.jump.addListener(_go);
  }

  void _go() {
    final index = widget.jump.value;
    if (index < 0) return;
    if (!scroll.itemScrollController.isAttached ||
        index >= buffer.nodes.length) {
      return;
    }
    scroll.itemScrollController.jumpTo(index: index + 1, alignment: .18);
    final node = buffer.nodes.elementAtOrNull(index);
    if (node?.delta != null) buffer.caret(index);
  }

  @override
  void dispose() {
    widget.jump.removeListener(_go);
    scroll.dispose();
    super.dispose();
  }

  void open(String id) {
    final target = context
        .read<AppNavigation>()
        .data
        .notes
        .where((n) => n.id == id && !n.dismissed)
        .firstOrNull;
    if (target != null) {
      widget.select(target);
    } else {
      ScaffoldMessenger.of(context).showSnackBar(
        const SnackBar(
          content: Text('Source unavailable. The excerpt is still here.'),
        ),
      );
    }
  }

  @override
  Widget build(BuildContext context) {
    final d = widget.d;
    return ManuscriptView(
      emptyHint: 'Write a thought…',
      headingHint: 'Heading',
      label: 'Note editor',
      buffer,
      d,
      scroll,
      blocks: {
        for (final kind in BlockKind.values.where((k) => k.custom))
          component(kind): ReadingBlockBuilder(buffer, open),
      },
      large: widget.large,
      focus: widget.focus,
      header: _Title(note, widget.focus, !d.split),
      footer: _Related(note, open, widget.insert, widget.showRelated),
    );
  }
}

class _Title extends StatefulWidget {
  const _Title(this.note, this.focus, this.compact);
  final Note note;
  final bool compact;
  final FocusNode focus;
  @override
  State<_Title> createState() => _Header();
}

class _Header extends State<_Title> {
  @override
  Widget build(BuildContext context) {
    final n = widget.note;
    return Padding(
      padding: const EdgeInsets.only(top: 11),
      child: Column(
        children: [
          Row(
            children: [
              if (n.inbox)
                const WpGlyph(Icons.edit_note_outlined, color: gold)
              else
                Jacket(n.book, 30),
              gap(10),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    text(
                      n.inbox
                          ? 'Inbox'
                          : '${books[n.book].title} · Ch. ${n.chapter}',
                      15,
                      color: gold,
                    ),
                    text(
                      n.tags.isEmpty ? 'You' : 'You · ${n.tags.join(' · ')}',
                      14,
                      color: muted,
                    ),
                  ],
                ),
              ),
              circle(
                'Favorite',
                n.favorite ? Icons.star : Icons.star_border,
                () => setState(() => n.favorite = !n.favorite),
                flat: true,
                tint: n.favorite ? gold : white,
              ),
            ],
          ),
          TextField(
            controller: n.title,
            textInputAction: TextInputAction.next,
            onSubmitted: (_) {
              n.manuscript.caret(0);
              widget.focus.requestFocus();
            },
            style: type(widget.compact ? 35 : 40, book: true),
            decoration: const InputDecoration(
              hintText: 'Untitled',
              border: InputBorder.none,
            ),
          ),
          if (n.source.isNotEmpty && !n.comparison)
            Container(
              alignment: Alignment.centerLeft,
              padding: const EdgeInsets.only(left: 14),
              margin: const EdgeInsets.symmetric(vertical: 10),
              decoration: const BoxDecoration(
                border: Border(left: BorderSide(width: 3, color: gold)),
              ),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  text(
                    'Chapter ${n.chapter}    ·    ${books[n.book].title}',
                    16,
                    color: gold,
                  ),
                  text(n.source, 20, book: true, height: 1.38),
                ],
              ),
            ),
        ],
      ),
    );
  }
}

class _Related extends StatelessWidget {
  const _Related(this.note, this.open, this.insert, this.showRelated);
  final bool showRelated;
  final Note note;
  final ValueChanged<String> open;
  final VoidCallback insert;
  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: note.manuscript,
    builder: (c, _) {
      final links = note.links.where((n) => !n.dismissed);
      final embedded = note.manuscript.content.parts.any(
        (part) =>
            part.kind == BlockKind.link || part.kind == BlockKind.research,
      );
      return Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          if (note.body.text.isEmpty)
            action(
              'Start from a template',
              Icons.note_add_outlined,
              insert,
              flat: true,
            )
          else if (showRelated && !embedded && links.isNotEmpty) ...[
            gap(18),
            text('Related', 16, color: muted),
            for (final other in links)
              Press(
                other.name,
                () => open(other.id),
                Padding(
                  padding: const EdgeInsets.symmetric(vertical: 10),
                  child: Row(
                    children: [
                      Jacket(other.book, 35),
                      gap(12),
                      Expanded(
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [
                            text(other.name, 17),
                            text(other.body.text, 14, lines: 1, color: muted),
                          ],
                        ),
                      ),
                      const WpGlyph(Icons.chevron_right, color: muted),
                    ],
                  ),
                ),
              ),
          ],
          gap(95),
        ],
      );
    },
  );
}
