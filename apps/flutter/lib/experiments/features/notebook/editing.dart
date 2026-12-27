import 'dart:async';

import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';

import '../../../kit.dart';
import '../../../ui/editor/manuscript.dart';
import '../../../ui/editor/paper.dart';
import '../../app/destination.dart';
import '../../app/navigation.dart';
import '../../books.dart';
import 'desk_panel.dart';
import 'evidence_grid.dart';
import 'references.dart';

class Editing {
  Editing(
    this.context,
    this.note,
    this.jump,
    this.zoom,
    this.openTool,
    this.chat,
  );
  final ValueChanged<DeskTool> openTool;
  final VoidCallback chat;
  final BuildContext context;
  final Note note;
  final ValueNotifier<int> jump;
  final VoidCallback zoom;
  AppNavigation get nav => context.read<AppNavigation>();
  Manuscript get buffer => note.manuscript;
  void go(int i) {
    jump.value = -1;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (context.mounted) jump.value = i;
    });
  }

  void insert(List<Piece> pieces, {bool write = false}) {
    final at = buffer.active + 1;
    unawaited(buffer.insert(pieces, focus: write));
    go(at);
  }

  void link() {
    final entries = nav.data.notes.where((n) => n != note && !n.dismissed);
    unawaited(
      sheet(
        context,
        'Link to note',
        ChooseNote(entries.toList(), (n) {
          insert([backlink(n)]);
        }),
      ),
    );
  }

  void outline() => sheet(
    context,
    'Outline',
    ListenableBuilder(
      listenable: buffer,
      builder: (c, _) => Column(
        children: [
          for (final (i, part) in buffer.content.parts.indexed)
            Row(
              children: [
                Expanded(
                  child: option(
                    context,
                    part.content.isEmpty
                        ? part.kind.label
                        : part.content.split('\n').first,
                    part.kind == BlockKind.heading
                        ? Icons.title
                        : Icons.short_text,
                    () => go(i),
                  ),
                ),
                if (i > 0)
                  circle(
                    'Move block ${i + 1} up',
                    Icons.arrow_upward,
                    () => buffer.move(i, -1),
                    flat: true,
                  ),
                if (i < buffer.nodes.length - 1)
                  circle(
                    'Move block ${i + 1} down',
                    Icons.arrow_downward,
                    () => buffer.move(i, 1),
                    flat: true,
                  ),
                circle(
                  'Remove block ${i + 1}',
                  Icons.remove,
                  () => buffer.remove(i),
                  flat: true,
                ),
              ],
            ),
          action('Undo', Icons.undo, buffer.undo),
        ],
      ),
    ),
  );
  void addResearch() {
    final linked = <Note>{
      ...note.related(nav.data.notes),
      for (final n in nav.data.notes.take(5))
        if (n != note) n,
    }.take(3).toList();
    unawaited(
      sheet(
        context,
        'Research view',
        Column(
          children: [
            for (final mode in VisualMode.values)
              option(context, mode.label, Icons.hub_outlined, () {
                insert([
                  ResearchMap.of(linked, mode: mode).block,
                  Piece(BlockKind.paragraph),
                ]);
              }),
          ],
        ),
      ),
    );
  }

  void blocks() => sheet(
    context,
    'Insert',
    Column(
      children: [
        option(context, 'Book passage', Icons.format_quote, () {
          final id = note.inbox ? nav.data.book : note.book;
          final chapter = nav.data.reading.at(id).chapter;
          final words = id == 0 && chapter == 6
              ? passage
              : id == 0
              ? excerpts[chapter]
              : books[id].line;
          insert([excerpt(id, chapter + 1, words), Piece(BlockKind.paragraph)]);
        }),
        option(
          context,
          'Heading',
          Icons.title,
          () => insert([Piece(BlockKind.heading)], write: true),
        ),
        option(
          context,
          'Checklist',
          Icons.checklist,
          () => insert([Piece(BlockKind.checklist)], write: true),
        ),
        option(
          context,
          'Table',
          Icons.table_chart_outlined,
          () =>
              insert([EvidenceGrid.blank().block, Piece(BlockKind.paragraph)]),
        ),
        option(context, 'Link to note', Icons.link, link),
        if (note.book == 0 || note.inbox)
          option(
            context,
            'Link to character',
            Icons.people_outline,
            () => sheet(
              context,
              'The River Gate',
              Column(
                children: [
                  for (final (i, name) in ['Mara', 'Jory', 'Elin'].indexed)
                    option(
                      context,
                      name,
                      Icons.person_outline,
                      () => insert([
                        Piece(
                          BlockKind.character,
                          content: '$name’s biography',
                          meta: {'character': i},
                        ),
                        Piece(BlockKind.paragraph),
                      ]),
                    ),
                ],
              ),
            ),
          ),
        option(
          context,
          'Research view',
          Icons.auto_awesome_outlined,
          addResearch,
        ),
        option(
          context,
          'Study outline',
          Icons.school_outlined,
          () => insert([
            for (final label in ['Question', 'Notes', 'Summary']) ...[
              Piece(BlockKind.heading, content: label),
              Piece(BlockKind.paragraph),
            ],
          ]),
        ),
        option(
          context,
          'Paragraph',
          Icons.format_quote,
          () => insert([Piece(BlockKind.paragraph)], write: true),
        ),
        option(
          context,
          'Callout',
          Icons.format_quote,
          () => insert([Piece(BlockKind.callout)], write: true),
        ),
        option(
          context,
          'Divider',
          Icons.horizontal_rule,
          () => insert([Piece(BlockKind.divider), Piece(BlockKind.paragraph)]),
        ),
      ],
    ),
  );
  void format() => sheet(
    context,
    'Format',
    Column(
      children: [
        Wrap(
          spacing: 6,
          children: [
            for (final (label, mark, icon) in [
              ('Bold', 'bold', Icons.format_bold),
              ('Italic', 'italic', Icons.format_italic),
              ('Underline', 'underline', Icons.format_underline),
              ('Strikethrough', 'strikethrough', Icons.strikethrough_s),
              ('Code', 'code', Icons.code),
            ])
              circle(label, icon, () {
                Navigator.pop(context);
                unawaited(buffer.mark(mark));
              }),
          ],
        ),
        option(context, 'Select across paragraphs', Icons.text_fields, () {
          final first = buffer.nodes.indexWhere((n) => n.delta != null);
          final last = buffer.nodes.lastIndexWhere((n) => n.delta != null);
          if (first >= 0) buffer.select(first, last);
        }),
        for (final (kind, icon) in [
          (BlockKind.paragraph, Icons.short_text),
          (BlockKind.heading, Icons.title),
          (BlockKind.checklist, Icons.checklist),
          (BlockKind.list, Icons.format_list_bulleted),
          (BlockKind.ordered, Icons.format_list_numbered),
          (BlockKind.callout, Icons.format_quote),
        ])
          option(context, kind.label, icon, () => buffer.style(kind)),
        option(context, 'Larger text', Icons.text_increase, zoom),
        option(context, 'Undo', Icons.undo, buffer.undo),
        option(context, 'Redo', Icons.redo, buffer.redo),
      ],
    ),
  );
  void more() => sheet(
    context,
    'Page options',
    Column(
      children: [
        option(
          context,
          'Sources and links',
          Icons.link,
          () => openTool(DeskTool.links),
        ),
        option(
          context,
          'Make a card',
          Icons.style_outlined,
          () => openTool(DeskTool.card),
        ),
        option(context, 'Continue in Ask', Icons.forum_outlined, chat),
        option(context, 'Outline', Icons.format_list_bulleted, outline),
        option(context, 'Undo', Icons.undo, buffer.undo),
        option(context, 'Redo', Icons.redo, buffer.redo),
        for (final (item, icon) in [
          (Destination.revisions, Icons.history),
          (Destination.suggestions, Icons.auto_awesome_outlined),
          (Destination.exportPage, Icons.ios_share),
          (Destination.highlights, Icons.highlight_outlined),
        ])
          option(context, item.label, icon, () => nav.go(item)),
      ],
    ),
  );
}

class ChooseNote extends StatefulWidget {
  const ChooseNote(this.notes, this.pick, {super.key});
  final List<Note> notes;
  final ValueChanged<Note> pick;
  @override
  State<ChooseNote> createState() => _ChooseState();
}

class _ChooseState extends State<ChooseNote> {
  String query = '';
  @override
  Widget build(BuildContext context) {
    final choices = widget.notes
        .where((n) => n.name.toLowerCase().contains(query))
        .toList();
    return Column(
      children: [
        TextField(
          decoration: const InputDecoration(hintText: 'Find a note'),
          onChanged: (s) => setState(() => query = s.toLowerCase().trim()),
        ),
        SizedBox(
          height: MediaQuery.sizeOf(context).height * .42,
          child: ListView.builder(
            primary: false,
            itemCount: choices.length,
            itemBuilder: (c, i) => option(
              context,
              choices[i].name,
              Icons.link,
              () => widget.pick(choices[i]),
            ),
          ),
        ),
      ],
    );
  }
}

extension on BlockKind {
  String get label => switch (this) {
    BlockKind.paragraph => 'Paragraph',
    BlockKind.heading => 'Heading',
    BlockKind.list => 'List',
    BlockKind.ordered => 'Numbered list',
    BlockKind.checklist => 'Checklist',
    BlockKind.callout => 'Callout',
    BlockKind.divider => 'Divider',
    BlockKind.passage => 'Book passage',
    BlockKind.link => 'Link to note',
    BlockKind.character => 'Link to character',
    BlockKind.table => 'Table',
    BlockKind.research => 'Research view',
    BlockKind.prompt => 'Study question',
  };
}
