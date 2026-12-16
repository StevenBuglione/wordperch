import 'features/ask/conversations.dart';
import 'package:provider/provider.dart';
import 'app/destination.dart';
import 'app/navigation.dart';
import 'package:flutter/material.dart';
import 'books.dart';
import 'kit.dart';
import 'presets.dart';

class Notebook extends StatefulWidget {
  const Notebook(
    this.d,
    this.data,
    this.open,
    this.back, {
    super.key,
    this.blank = false,
  });
  final Display d;
  final Session data;
  final Open open;
  final VoidCallback back;
  final bool blank;
  @override
  State<Notebook> createState() => _NotebookState();
}

class _NotebookState extends State<Notebook> {
  Session get data => widget.data;
  Note get note => data.selected;
  late bool rail = !widget.blank;
  int? book;
  String query = '';
  bool find = false, bold = false, large = false;
  final bodyFocus = FocusNode();
  @override
  void dispose() {
    bodyFocus.dispose();
    super.dispose();
  }

  void create() {
    data.create();
    widget.open(Scene.blank);
  }

  void select(Note n) {
    setState(() => data.selected = n);
    if (!widget.d.split) widget.open(Scene.blank);
  }

  void insert(String value) {
    final c = note.body;
    final selection = c.selection;
    final a = selection.isValid ? selection.start : c.text.length;
    final b = selection.isValid ? selection.end : a;
    c.value = TextEditingValue(
      text: c.text.replaceRange(a, b, value),
      selection: TextSelection.collapsed(offset: a + value.length),
    );
    bodyFocus.requestFocus();
  }

  void blocks() => sheet(
    context,
    'Insert',
    Column(
      children: [
        option(
          context,
          'Book passage',
          Icons.format_quote,
          () => insert(
            '${note.body.text.isEmpty ? "" : "\n"}“${books[note.book].line.split(".").first}.”\n— ${books[note.book].title}\n',
          ),
        ),
        option(
          context,
          'Study outline',
          Icons.checklist,
          () => insert('Question\n\nNotes\n\nSummary\n'),
        ),
        option(
          context,
          'Link a note',
          Icons.link,
          () => insert(
            '[[${data.notes.firstWhere((n) => n != note).title.text}]]',
          ),
        ),
      ],
    ),
  );
  void style() => sheet(
    context,
    'Note style',
    Column(
      children: [
        option(
          context,
          'Strong',
          Icons.format_bold,
          () => setState(() => bold = !bold),
          selected: bold,
        ),
        option(
          context,
          'Review suggestions',
          Icons.auto_awesome_outlined,
          () => context.read<AppNavigation>().go(Destination.suggestions),
        ),
        option(
          context,
          'Earlier drafts',
          Icons.history,
          () => context.read<AppNavigation>().go(Destination.revisions),
        ),
        option(
          context,
          'Larger body',
          Icons.text_fields,
          () => setState(() => large = !large),
          selected: large,
        ),
      ],
    ),
  );
  void ask() {
    final chats = context.read<Conversations>();
    final thread = chats.threadFor(note);
    if (thread != null && thread.turns.isNotEmpty) {
      chats.open(thread);
      data.scope = thread.turns.last.scope;
      data.prompt = thread.turns.last.prompt;
      data.answer = thread.turns.last.answer;
      widget.open(Scene.answer);
      return;
    }
    data.contextBook = note.book;
    widget.open(Scene.ask);
  }

  void booksMenu() => sheet(
    context,
    'Books & topics',
    Column(
      children: [
        option(
          context,
          'All notes',
          Icons.library_books_outlined,
          () => setState(() => book = null),
          selected: book == null,
        ),
        option(
          context,
          'Highlights',
          Icons.highlight,
          () => context.read<AppNavigation>().go(Destination.highlights),
        ),
        option(
          context,
          'Saved study',
          Icons.bookmark_outline,
          () => context.read<AppNavigation>().go(Destination.savedView),
        ),
        for (final id in data.notes.map((n) => n.book).toSet())
          option(
            context,
            books[id].title,
            Icons.menu_book,
            () => setState(() => book = id),
            selected: book == id,
          ),
      ],
    ),
  );
  Widget index(Display d) {
    final compact = d.split;
    final items = data.notes
        .where((n) => n.body.text.isNotEmpty || n.title.text.isNotEmpty)
        .where(
          (n) =>
              (book == null || book == n.book) &&
              (n.title.text + n.body.text).toLowerCase().contains(query),
        )
        .toList();
    return Column(
      children: [
        between([
          Flexible(
            child: FittedBox(
              fit: BoxFit.scaleDown,
              child: text('Notebook', compact ? 23 : 36, book: true),
            ),
          ),
          Row(
            children: [
              circle(
                'Search notes',
                Icons.search,
                () => setState(() {
                  find = !find;
                  query = '';
                }),
                flat: true,
              ),
              circle('Filter by book', Icons.more_horiz, booksMenu, flat: true),
              if (!compact)
                circle(
                  'New note',
                  Icons.edit_outlined,
                  create,
                  primary: true,
                  size: 40,
                ),
            ],
          ),
        ]),
        if (find)
          TextField(
            autofocus: true,
            decoration: const InputDecoration(hintText: 'Search notes'),
            onChanged: (s) => setState(() => query = s.toLowerCase()),
          ),
        if (!d.short && !find) ...[
          gap(14),
          Press(
            'Books & topics',
            booksMenu,
            Row(
              children: [
                Jacket(0, 29),
                Jacket(3, 29),
                gap(10),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      text('Books & topics', 17, bold: true),
                      text('24 journals', 14, color: muted),
                    ],
                  ),
                ),
                const Icon(Icons.chevron_right, color: muted),
              ],
            ),
          ),
          gap(10),
          between([
            action(
              'Inbox',
              Icons.inbox_outlined,
              () => setState(() => book = null),
              flat: true,
            ),
            text('0', 14, color: muted),
          ]),
          if (compact)
            Align(
              alignment: Alignment.centerLeft,
              child: action(
                'New in Inbox',
                Icons.add,
                create,
                flat: true,
                tint: gold,
              ),
            ),
        ],
        const Divider(height: 10, color: glass),
        between([
          Flexible(
            child: Press(
              'All notes',
              booksMenu,
              DisclosureLabel(
                book == null ? 'All notes' : books[book!].title,
                18,
                color: gold,
              ),
            ),
          ),
          action(
            query.isEmpty && book == null ? '246' : '${items.length}',
            Icons.tune,
            booksMenu,
            flat: true,
            tint: muted,
          ),
        ]),
        Expanded(
          child: items.isEmpty
              ? Center(child: text('No matching notes', 16, color: muted))
              : ListView.builder(
                  padding: EdgeInsets.zero,
                  itemCount: items.length,
                  itemBuilder: (ctx, i) {
                    final n = items[i];
                    return Press(
                      'Open note ${n.title.text}',
                      () => select(n),
                      Container(
                        padding: EdgeInsets.symmetric(
                          horizontal: 8,
                          vertical: compact ? 12 : 16,
                        ),
                        decoration: pane(
                          fill: n == note && compact
                              ? glass
                              : Colors.transparent,
                          radius: 16,
                        ),
                        child: Row(
                          children: [
                            Jacket(n.book, compact ? 42 : 50),
                            gap(12),
                            Expanded(
                              child: ListenableBuilder(
                                listenable: Listenable.merge([n.title, n.body]),
                                builder: (c, _) => Column(
                                  crossAxisAlignment: CrossAxisAlignment.start,
                                  children: [
                                    Row(
                                      children: [
                                        if (n.favorite)
                                          const Icon(
                                            Icons.star_outline,
                                            color: gold,
                                            size: 17,
                                          ),
                                        Expanded(
                                          child: text(
                                            n.title.text.isEmpty
                                                ? 'Untitled'
                                                : n.title.text,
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
                                      '${books[n.book].title}  ·  Ch. ${n == data.notes.last ? 1 : 6}',
                                      compact ? 13 : 14,
                                      lines: 1,
                                      color: n == note && compact
                                          ? gold
                                          : muted,
                                    ),
                                  ],
                                ),
                              ),
                            ),
                          ],
                        ),
                      ),
                      radius: 16,
                    );
                  },
                ),
        ),
        const Divider(height: 1, color: glass),
        between([
          Flexible(
            child: action(
              'Review cards',
              Icons.history,
              () => sheet(
                context,
                'Study question',
                Column(
                  children: [
                    text(question, 22, book: true),
                    option(
                      context,
                      'Read explanation',
                      Icons.menu_book,
                      () => widget.open(Scene.answer),
                    ),
                  ],
                ),
              ),
              flat: true,
            ),
          ),
          text('2 due  ›', 15, color: gold),
        ]),
      ],
    );
  }

  Widget editor(Display d) {
    final compact = !d.split;
    final sample = note == data.original;
    void toggleRail() {
      if (compact) {
        widget.back();
      } else {
        setState(() => rail = !rail);
      }
    }

    final bar = Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        if (compact)
          circle('Insert', Icons.add, blocks, flat: true)
        else
          action('Insert', Icons.add, blocks, flat: true),
        if (compact)
          circle('Format', Icons.text_fields, style, flat: true)
        else
          action('Format', Icons.text_fields, style, flat: true),
        circle('Link note', Icons.link, blocks, flat: true),
        circle(
          'Study outline',
          Icons.lightbulb_outline,
          () => insert('Question\n\nNotes\n\nSummary\n'),
          flat: true,
        ),
        if (!compact)
          circle(
            'Bullet list',
            Icons.format_list_bulleted,
            () => insert('\n• '),
            flat: true,
          ),
        action('Ask', Icons.graphic_eq, ask, tint: gold, flat: true),
      ],
    );
    return Column(
      children: [
        Row(
          children: [
            circle(
              compact ? 'Back to notes' : 'Toggle sidebar',
              compact ? Icons.chevron_left : Icons.view_sidebar_outlined,
              toggleRail,
              flat: true,
            ),
            Expanded(child: text('Reading journal', 15, lines: 1)),
            circle('Source book', Icons.menu_book_outlined, () {
              data.choose(note.book);
              widget.open(Scene.details);
            }, flat: true),
            circle('More options', Icons.more_horiz, blocks, flat: true),
            if (compact)
              circle('Done', Icons.check, widget.back, primary: true, size: 38)
            else
              circle(
                'Focus document',
                Icons.open_in_full,
                toggleRail,
                flat: true,
              ),
          ],
        ),
        if (!compact) ...[
          Align(
            alignment: Alignment.centerLeft,
            child: FittedBox(fit: BoxFit.scaleDown, child: bar),
          ),
          const Divider(color: glass),
        ],
        Expanded(
          child: ListView(
            key: ObjectKey(note),
            padding: const EdgeInsets.symmetric(vertical: 14),
            children: [
              Row(
                children: [
                  if (sample)
                    Jacket(note.book, 30)
                  else
                    const Icon(Icons.edit_note_outlined, color: gold),
                  gap(10),
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        text(
                          sample ? 'The River Gate  ·  Ch. 6' : 'Inbox',
                          15,
                          color: gold,
                        ),
                        text(
                          sample ? 'You  ·  Trust' : 'You',
                          14,
                          color: muted,
                        ),
                      ],
                    ),
                  ),
                  circle(
                    'Favorite',
                    note.favorite ? Icons.star : Icons.star_border,
                    () => setState(() => note.favorite = !note.favorite),
                    flat: true,
                    tint: note.favorite ? gold : white,
                  ),
                ],
              ),
              TextField(
                controller: note.title,
                textInputAction: TextInputAction.next,
                onSubmitted: (_) => bodyFocus.requestFocus(),
                style: type(compact ? 35 : 40, book: true),
                decoration: const InputDecoration(
                  hintText: 'Untitled',
                  border: InputBorder.none,
                ),
              ),
              if (sample)
                Container(
                  padding: const EdgeInsets.symmetric(
                    horizontal: 18,
                    vertical: 8,
                  ),
                  decoration: const BoxDecoration(
                    border: Border(left: BorderSide(color: gold, width: 3)),
                  ),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      text('Chapter 6    ·    The River Gate', 16, color: gold),
                      gap(6),
                      text(quote, 21, book: true, height: 1.38),
                    ],
                  ),
                ),
              TextField(
                controller: note.body,
                focusNode: bodyFocus,
                maxLines: null,
                minLines: 1,
                keyboardType: TextInputType.multiline,
                style: type(large ? 25 : 19, height: 1.5, bold: bold),
                decoration: const InputDecoration(
                  hintText: 'Write a thought…',
                  border: InputBorder.none,
                ),
              ),
              if (sample) ...[
                gap(8),
                const DisclosureLabel(
                  'An hour after the bell',
                  25,
                  leading: true,
                ),
                gap(12),
                text(
                  'I thought the key was the important part. Reading it again, I keep coming back to the hour Jory could have spent anywhere else.',
                  19,
                  height: 1.5,
                ),
                gap(16),
                between([
                  text('Related', 15),
                  action(
                    'Explore links',
                    Icons.link,
                    ask,
                    flat: true,
                    tint: gold,
                  ),
                ]),
                Press(
                  'A map that tells time',
                  () => select(
                    data.notes.firstWhere((n) => n.book == 0 && n != note),
                  ),
                  Row(
                    children: [
                      Jacket(0, 36),
                      gap(12),
                      Expanded(child: text('A map that tells time', 18)),
                      const Icon(Icons.chevron_right),
                    ],
                  ),
                ),
              ] else
                ValueListenableBuilder(
                  valueListenable: note.body,
                  builder: (ctx, v, _) => v.text.isEmpty
                      ? Align(
                          alignment: Alignment.centerLeft,
                          child: action(
                            'Start from a template',
                            Icons.note_add_outlined,
                            blocks,
                            flat: true,
                          ),
                        )
                      : const SizedBox(),
                ),
            ],
          ),
        ),
        if (compact)
          FittedBox(
            fit: BoxFit.scaleDown,
            child: Container(decoration: pane(), child: bar),
          ),
      ],
    );
  }

  @override
  Widget build(BuildContext context) {
    final d = widget.d;
    if (d.couch) {
      return Center(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            const Jacket(0, 192),
            gap(28),
            text('Notebook', 66, book: true),
            gap(15),
            text('Two cards to review   ·   The River Gate', 27, color: muted),
            gap(28),
            Row(
              mainAxisAlignment: MainAxisAlignment.center,
              children: [
                action(
                  'Review cards',
                  Icons.history,
                  () => widget.open(Scene.answer),
                  tv: true,
                  primary: true,
                  first: true,
                ),
                gap(22),
                action(
                  'Study a passage',
                  Icons.menu_book,
                  () => widget.open(Scene.reader),
                  tv: true,
                ),
                gap(22),
                action('Talk it through', Icons.graphic_eq, ask, tv: true),
                gap(22),
                action('Open privately', Icons.phone_iphone, create, tv: true),
              ],
            ),
          ],
        ),
      );
    }
    final side = d.short
        ? 64.0
        : d.narrow
        ? 35.0
        : 18.0;
    return Padding(
      padding: EdgeInsets.fromLTRB(
        side,
        d.mobile ? d.top + 9 : d.header,
        side,
        widget.blank ? d.bottom + 10 : d.footer + 8,
      ),
      child: !d.split
          ? widget.blank
                ? editor(d)
                : index(d)
          : Row(
              children: [
                if (rail)
                  Container(
                    width: d.w >= 1000 ? 294 : 247,
                    margin: const EdgeInsets.only(right: 22),
                    padding: const EdgeInsets.all(12),
                    decoration: pane(
                      radius: 22,
                      fill: const Color(0x14ffffff),
                      line: glass,
                    ),
                    child: index(d),
                  ),
                Expanded(
                  child: Align(
                    alignment: Alignment.topCenter,
                    child: ConstrainedBox(
                      constraints: const BoxConstraints(maxWidth: 755),
                      child: editor(d),
                    ),
                  ),
                ),
              ],
            ),
    );
  }
}
