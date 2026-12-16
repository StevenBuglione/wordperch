import 'package:flutter/material.dart';
import '../../kit.dart';
import '../../books.dart';
import 'references.dart';
import 'paper.dart';
import 'editing.dart';
import 'journal_menu.dart';

class Connections extends StatefulWidget {
  const Connections(
    this.data,
    this.follow,
    this.close,
    this.collection, {
    super.key,
    this.other,
  });
  final Session data;
  final Note? other;
  final ValueChanged<Note> follow;
  final VoidCallback close, collection;
  @override
  State<Connections> createState() => _Connections();
}

class _Connections extends State<Connections> {
  late final note = widget.data.selected;
  late final journal = widget.data.journal;
  late Note? other = widget.other;
  void compare() {
    sheet(
      context,
      'Compare with',
      ChooseNote(
        journal.notes.where((n) => n != note).toList(),
        (n) => setState(() => other = n),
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
                note.manuscript.insert([backlink(target)]);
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
            action('Insert at cursor', Icons.add, () {
              note.manuscript.insert([
                excerpt(note.book, note.chapter, note.source),
              ]);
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
            gap(14),
          ],
          text('Linked here', 15, color: gold),
          if (related.isEmpty)
            text('Choose a note below to make a connection.', 15, color: muted),
        ],
        for (final page in related)
          action(
            page.name,
            Icons.link,
            () => widget.follow(page),
            flat: true,
            arrow: true,
          ),
        action('Compare with', Icons.add, compare, flat: true),
        if (related.isNotEmpty)
          action('Insert comparison', Icons.hub_outlined, () {
            note.manuscript.insert([
              ResearchMap.of([note, ...related]).block,
            ]);
            widget.close();
          }, flat: true),
        if (journal.trail.isNotEmpty)
          action(
            'Previous note',
            Icons.arrow_back,
            () => widget.follow(journal.trail.last),
            flat: true,
          ),
      ],
    );
  }
}
