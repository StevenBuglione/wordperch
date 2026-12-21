import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../../kit.dart';
import '../../../ui/editor/paper.dart';
import '../../books.dart';
import '../../catalog/jacket.dart';
import 'editing.dart';
import 'journal_menu.dart';
import 'pinned_passages.dart';
import 'references.dart';

class Connections extends StatefulWidget {
  const Connections(
    this.data,
    this.follow,
    this.close,
    this.collection, {
    super.key,
    this.other,
    required this.link,
  });
  final Session data;
  final Note? other;
  final ValueChanged<Note> follow;
  final VoidCallback close, collection, link;
  @override
  State<Connections> createState() => _Connections();
}

class _Connections extends State<Connections> {
  late final note = widget.data.selected;
  late final journal = widget.data.journal;
  late Note? other = widget.other;
  void compare() {
    unawaited(
      sheet(
        context,
        'Compare with',
        ChooseNote(
          journal.notes.where((n) => n != note).toList(),
          (n) => setState(() => other = n),
        ),
      ),
    );
  }

  void group(Note linked) {
    JournalMenu(context, journal, widget.collection).collect([note, linked]);
  }

  @override
  Widget build(BuildContext context) {
    final related = note.related(journal.notes);
    final target = other;
    final outgoing = note.references.toSet();
    final linked = related.where(
      (n) =>
          !n.dismissed && (note.links.contains(n) || outgoing.contains(n.id)),
    );
    final incoming = related.where(
      (n) =>
          !n.dismissed &&
          (n.links.contains(note) || n.references.contains(note.id)),
    );
    final sources = note.manuscript.content.parts.where(
      (p) => p.kind == BlockKind.passage,
    );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (target != null) ...[
          text('Across books', 15, color: gold),
          gap(9),
          for (final page in [note, target]) ...[
            Row(
              children: [
                Jacket(page.book, 38),
                gap(10),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      text(page.name, 17, bold: true),
                      text(
                        '${books[page.book].title} · Ch. ${page.chapter}',
                        14,
                        color: muted,
                      ),
                    ],
                  ),
                ),
              ],
            ),
            gap(10),
          ],
          text(
            related.contains(target) ? 'Linked' : 'Compare passages',
            15,
            color: gold,
          ),
          gap(10),
          text(target.body.text, 16, lines: 4),
          gap(12),
          text(target.source, 18, book: true, lines: 6),
          if (!related.contains(target))
            action(
              'Link pages',
              Icons.link,
              () => setState(() {
                unawaited(note.manuscript.insert([backlink(target)]));
              }),
              primary: true,
            )
          else
            action(
              'Follow link',
              Icons.arrow_forward,
              () => widget.follow(target),
              flat: true,
              tint: gold,
            ),
          action(
            'Collect both',
            Icons.create_new_folder_outlined,
            () => group(target),
            flat: true,
          ),
          if (journal.groups.values.any(
            (g) => g.contains(note) && g.contains(target),
          ))
            action(
              'Open collection',
              Icons.folder_open,
              widget.collection,
              flat: true,
            ),
          const Divider(color: glass),
        ] else ...[
          if (note.source.isNotEmpty) ...[
            text(
              'Chapter ${note.chapter}   ·   ${books[note.book].title}',
              14,
              color: gold,
            ),
            gap(9),
            text(note.source, 18, book: true),
            PinAction(note, (
              book: note.book,
              chapter: note.chapter,
              words: note.source,
            )),
            action('Insert at cursor', Icons.add, () {
              unawaited(
                note.manuscript.insert([
                  excerpt(note.book, note.chapter, note.source),
                ]),
              );
              widget.close();
            }, flat: true),
          ],
          for (final p in sources) ...[
            text(
              'Chapter ${p.meta["chapter"]}   ·   ${books[p.meta['book'] as int].title}',
              14,
              color: gold,
            ),
            text(p.content, 18, book: true),
            PinAction(note, (
              book: p.meta['book'] as int,
              chapter: p.meta['chapter'] as int,
              words: p.content,
            )),
            gap(14),
          ],
          if (linked.isNotEmpty) _Links('Linked notes', linked, widget.follow),
          if (incoming.isNotEmpty)
            _Links('Linked here', incoming, widget.follow, preview: true),
          if (related.isEmpty)
            text('Choose a note below to make a connection.', 15, color: muted),
        ],
        if (target != null)
          for (final page in related.where((p) => !p.dismissed))
            action(
              page.name,
              Icons.link,
              () => widget.follow(page),
              flat: true,
              arrow: true,
            ),
        if (target == null)
          action('Link a note', Icons.add, widget.link, flat: true, tint: gold),
        action('Compare with', Icons.add, compare, flat: true),
        if (related.isNotEmpty)
          action('Insert comparison', Icons.hub_outlined, () {
            unawaited(
              note.manuscript.insert([
                ResearchMap.of([note, ...related]).block,
              ]),
            );
            widget.close();
          }, flat: true),
      ],
    );
  }
}

class _Links extends StatelessWidget {
  const _Links(this.heading, this.pages, this.follow, {this.preview = false});
  final String heading;
  final Iterable<Note> pages;
  final ValueChanged<Note> follow;
  final bool preview;

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      text(heading, 15, color: gold),
      for (final page in pages)
        Press(
          'Open ${page.name}',
          () => follow(page),
          Padding(
            padding: const EdgeInsets.symmetric(vertical: 10),
            child: Row(
              children: [
                Jacket(page.book, 34),
                gap(13),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      text(page.name, 16, lines: 1),
                      text(
                        '${books[page.book].title} · Ch. ${page.chapter}',
                        14,
                        color: muted,
                        lines: 1,
                      ),
                      if (preview)
                        text(page.body.text, 14, lines: 1, color: muted),
                    ],
                  ),
                ),
              ],
            ),
          ),
          radius: 10,
        ),
    ],
  );
}
