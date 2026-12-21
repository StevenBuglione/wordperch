import 'package:material_ui/material_ui.dart';

import '../../../kit.dart';
import '../../../presets.dart';
import '../../../ui/wp_glyph.dart';
import '../../books.dart';
import '../../catalog/jacket.dart';
import 'journal.dart';
import 'journal_menu.dart';

class JournalIndex extends StatefulWidget {
  const JournalIndex(
    this.d,
    this.data,
    this.select,
    this.create,
    this.practice, {
    super.key,
  });
  final Session data;
  final Display d;
  final ValueChanged<Note> select;
  final VoidCallback create, practice;
  @override
  State<JournalIndex> createState() => _Index();
}

class _Index extends State<JournalIndex> {
  Journal get journal => widget.data.journal;
  late final field = TextEditingController(text: journal.query);
  bool get showSearch =>
      journal.query.isNotEmpty || journal.filter.shelf == Shelf.group;
  late bool find = showSearch;
  bool selecting = false;
  void refresh() {
    setState(() {
      if (field.text != journal.query) {
        field.text = journal.query;
      }
      find = showSearch;
      selecting = journal.selected.isNotEmpty;
    });
  }

  @override
  void dispose() {
    field.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final d = widget.d;
    final compact = d.split;
    final menu = JournalMenu(context, journal, refresh);
    final items = journal.results;
    final selected = journal.selected;
    void search() {
      setState(() {
        find = !find;
        field.clear();
        journal.search('');
      });
    }

    void reset() {
      journal.choose(Shelf.all);
      refresh();
    }

    void toggle() {
      setState(() {
        if (selecting) selected.clear();
        selecting = !selecting;
      });
    }

    return Column(
      children: [
        Row(
          children: [
            Expanded(
              child: FittedBox(
                fit: BoxFit.scaleDown,
                alignment: Alignment.centerLeft,
                child: text('Notebook', compact ? 23 : 36, book: true),
              ),
            ),
            circle(
              'Search notes',
              find ? Icons.search_off : Icons.search,
              search,
              flat: true,
            ),
            circle('Filter by book', Icons.more_horiz, menu.scopes, flat: true),
            if (!compact || d.h < 690)
              circle(
                'New note',
                Icons.edit_outlined,
                widget.create,
                primary: true,
                size: 40,
              ),
          ],
        ),
        if (find)
          TextField(
            controller: field,
            autofocus: journal.query.isEmpty,
            decoration: InputDecoration(
              hintText: 'Search notes and passages',
              prefixIcon: const WpGlyph(Icons.search, size: 20),
              filled: true,
              fillColor: glass,
              border: OutlineInputBorder(
                borderRadius: BorderRadius.circular(20),
                borderSide: BorderSide.none,
              ),
              suffixIcon: journal.query.isNotEmpty
                  ? IconButton(
                      tooltip: 'Save search',
                      icon: const WpGlyph(Icons.bookmark_add_outlined),
                      onPressed: menu.save,
                    )
                  : null,
            ),
            onChanged: (v) => setState(() => journal.search(v)),
          ),
        if (journal.filtering && !d.short)
          Align(
            alignment: Alignment.centerLeft,
            child: action('All notes', Icons.chevron_left, reset, flat: true),
          ),
        if (!d.short && !find && !selecting) ...[
          gap(14),
          Press(
            'Books & topics',
            menu.scopes,
            Row(
              children: [
                const Jacket(0, 43),
                gap(14),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      text('Books & topics', 17, bold: true, lines: 1),
                      text(
                        '${journal.options(Facet.book).length} journals',
                        14,
                        color: muted,
                      ),
                    ],
                  ),
                ),
                const WpGlyph(Icons.chevron_right, color: muted),
              ],
            ),
          ),
          gap(10),
          between([
            action('Inbox', Icons.inbox_outlined, () {
              journal.choose(Shelf.inbox);
              refresh();
            }, flat: true),
            text(
              '${journal.notes.where((n) => n.inbox && (n.title.text.isNotEmpty || n.body.text.isNotEmpty)).length}',
              14,
              color: muted,
            ),
          ]),
          if (compact && d.h >= 690)
            Align(
              alignment: Alignment.centerLeft,
              child: action(
                'New in Inbox',
                Icons.add,
                widget.create,
                flat: true,
                tint: gold,
              ),
            ),
        ],
        const Divider(height: 10, color: glass),
        Row(
          children: [
            Expanded(
              child: Press(
                'Choose collection',
                menu.scopes,
                DisclosureLabel(journal.label, 17, color: gold),
              ),
            ),
            text('${items.length}', 14, color: muted),
            if (journal.filtering && d.short)
              circle(
                'Reset filters',
                Icons.filter_alt_off_outlined,
                reset,
                flat: true,
                size: 38,
              ),
            circle(
              selecting ? 'Stop selecting' : 'Select notes',
              selecting ? Icons.close : Icons.checklist,
              toggle,
              flat: true,
              size: 39,
            ),
          ],
        ),
        if (selecting)
          Row(
            children: [
              Expanded(
                child: text(
                  '${selected.length} selected',
                  15,
                  color: muted,
                  lines: 1,
                ),
              ),
              if (selected.isNotEmpty) ...[
                circle(
                  'Tag notes',
                  Icons.tag,
                  () => menu.name('Tag notes', 'Topic', journal.tag),
                  flat: true,
                ),
                circle(
                  'Collect notes',
                  Icons.create_new_folder_outlined,
                  () => menu.collect(selected),
                  flat: true,
                ),
              ],
            ],
          )
        else if (journal.canUndo)
          action('Undo tag', Icons.undo, () {
            journal.undoTag();
            refresh();
          }, flat: true),
        Expanded(
          child: items.isEmpty
              ? Center(child: text('No matching notes', 16, color: muted))
              : ListView.builder(
                  key: PageStorageKey(journal.filter),
                  padding: EdgeInsets.zero,
                  itemCount: items.length,
                  itemBuilder: (c, i) {
                    final n = items[i];
                    return _Entry(
                      n,
                      compact,
                      selecting,
                      selecting
                          ? selected.contains(n)
                          : compact && widget.data.selected == n,
                      () {
                        if (selecting) {
                          setState(() {
                            if (!selected.add(n)) selected.remove(n);
                          });
                        } else {
                          widget.select(n);
                        }
                      },
                    );
                  },
                ),
        ),
        if (!find) ...[
          const Divider(height: 1, color: glass),
          between([
            Flexible(
              child: FittedBox(
                fit: BoxFit.scaleDown,
                child: action(
                  'Review cards',
                  Icons.history,
                  widget.practice,
                  flat: true,
                ),
              ),
            ),
            text('${widget.data.deck.due.length} due  ›', 15, color: gold),
          ]),
        ],
      ],
    );
  }
}

class _Entry extends StatelessWidget {
  const _Entry(
    this.note,
    this.compact,
    this.selecting,
    this.chosen,
    this.press,
  );
  final Note note;
  final bool compact, selecting, chosen;
  final VoidCallback press;
  @override
  Widget build(BuildContext context) {
    final n = note;
    return ListenableBuilder(
      listenable: Listenable.merge([n.title, n.body]),
      builder: (c, _) => Press(
        '${selecting ? "Select" : "Open"} note ${n.name}',
        press,
        Container(
          padding: EdgeInsets.symmetric(
            horizontal: 8,
            vertical: compact ? 12 : 16,
          ),
          decoration: pane(
            fill: chosen ? glass : Colors.transparent,
            radius: 16,
          ),
          child: Row(
            children: [
              if (selecting)
                WpGlyph(
                  chosen ? Icons.check_circle : Icons.circle_outlined,
                  color: chosen ? gold : muted,
                )
              else if (n.inbox)
                const WpGlyph(Icons.edit_note_outlined, color: muted)
              else
                Jacket(n.book, compact ? 42 : 50),
              gap(12),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Row(
                      children: [
                        if (n.favorite)
                          const WpGlyph(
                            Icons.star_outline,
                            color: gold,
                            size: 17,
                          ),
                        Expanded(
                          child: text(
                            n.name,
                            compact ? 17 : 19,
                            bold: true,
                            lines: 1,
                          ),
                        ),
                      ],
                    ),
                    gap(3),
                    text(
                      n.body.text,
                      compact ? 15 : 16,
                      lines: 1,
                      color: muted,
                    ),
                    gap(4),
                    text(
                      n.inbox
                          ? 'Inbox'
                          : '${books[n.book].title}  ·  Ch. ${n.chapter}',
                      compact ? 13 : 14,
                      lines: 1,
                      color: chosen ? gold : muted,
                    ),
                  ],
                ),
              ),
            ],
          ),
        ),
        radius: 16,
      ),
    );
  }
}
