import 'dart:async';

import 'package:appflowy_editor/appflowy_editor.dart' as af;
import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';

import '../../../kit.dart';
import '../../../ui/editor/editor_codec.dart';
import '../../../ui/editor/manuscript.dart';
import '../../../ui/editor/paper.dart';
import '../../app/destination.dart';
import '../../app/navigation.dart';
import '../../books.dart';
import 'research_view.dart';
import 'table_view.dart';

class ReadingBlockBuilder extends af.BlockComponentBuilder {
  ReadingBlockBuilder(this.manuscript, this.open);
  final Manuscript manuscript;
  final ValueChanged<String> open;
  @override
  af.BlockComponentWidget build(af.BlockComponentContext block) =>
      _ReadingBlock(
        key: block.node.key,
        node: block.node,
        configuration: configuration,
        buffer: manuscript,
        open: open,
      );
}

class _ReadingBlock extends af.BlockComponentStatelessWidget {
  const _ReadingBlock({
    required super.node,
    required super.key,
    required super.configuration,
    required this.buffer,
    required this.open,
  });
  final Manuscript buffer;
  final ValueChanged<String> open;
  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: node,
    builder: (c, _) {
      final piece = fromNode(node);
      final fields = piece.meta;
      void change(Piece updated) {
        final at = buffer.nodes.indexOf(node);
        if (at >= 0) unawaited(buffer.update(at, updated));
      }

      return Padding(
        padding: const EdgeInsets.symmetric(vertical: 9),
        child: switch (piece.kind) {
          BlockKind.table => EvidenceTable(piece, change, buffer.undo),
          BlockKind.research => ResearchView(piece, change, open),
          BlockKind.character => Align(
            alignment: Alignment.centerLeft,
            child: action(
              piece.content,
              Icons.person_outline,
              () => context.read<AppNavigation>().go(
                Destination.sceneBio,
                id: fields['character'] as int,
              ),
              tint: gold,
              flat: true,
            ),
          ),
          BlockKind.link => Align(
            alignment: Alignment.centerLeft,
            child: action(
              piece.content,
              Icons.link,
              () => open(fields['id'] as String),
              tint: gold,
              flat: true,
            ),
          ),
          BlockKind.passage => _Citation(piece),
          BlockKind.prompt => ExpansionTile(
            title: text(piece.content, 18),
            children: [
              if (fields['answer'] != null)
                text(fields['answer'] as String, 17, color: muted),
            ],
          ),
          _ => text(piece.content, 17),
        },
      );
    },
  );
}

class _Citation extends StatelessWidget {
  const _Citation(this.piece);
  final Piece piece;
  @override
  Widget build(BuildContext context) {
    final nav = context.read<AppNavigation>();
    final book = piece.meta['book'] as int;
    final chapter = piece.meta['chapter'] as int;
    final title = 'Chapter $chapter    ·    ${books[book].title}';
    return Press(
      'Open $title',
      () {
        nav.data.choose(book, chapter - 1);
        nav.go(Destination.page);
      },
      Container(
        padding: const EdgeInsets.only(left: 16),
        decoration: const BoxDecoration(
          border: Border(left: BorderSide(color: gold, width: 3)),
        ),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            text(title, 16, color: gold),
            gap(6),
            text(piece.content, 21, book: true, height: 1.38),
          ],
        ),
      ),
      radius: 6,
    );
  }
}
