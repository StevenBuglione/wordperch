import 'features/notebook/document_view.dart';
import 'features/notebook/editing.dart';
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
    this.present = true,
    this.panel,
  });
  final Display d;
  final Destination? panel;
  final Session data;
  final Open open;
  final VoidCallback back;
  final bool blank, present;
  @override
  State<Notebook> createState() => _NotebookState();
}

class _NotebookState extends State<Notebook> {
  Session get data => widget.data;
  Note get note => data.selected;
  late bool rail = !widget.blank;
  int? book;
  String query = '';
  bool find = false, large = false;
  final bodyFocus = FocusNode();
  @override
  void initState() {
    super.initState();
    final panel = widget.panel;
    if (panel != Destination.outline && panel != Destination.block) return;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted || !widget.present || widget.d.couch) return;
      if (panel == Destination.block) {
        editing.blocks();
      } else {
        editing.outline();
      }
    });
  }

  @override
  void dispose() {
    jump.dispose();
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

  final jump = ValueNotifier(-1);
  Editing get editing =>
      Editing(context, note, jump, () => setState(() => large = !large));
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
    // The active visit owns the buffer's selection, scroll and keyboard
    // services. Retained history pages must not mount a second editor.
    if (!widget.present) return const SizedBox.shrink();
    final compact = !d.split;
    final blocks = editing.blocks, style = editing.format;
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
        circle('Link note', Icons.link, editing.link, flat: true),
        circle(
          'Research view',
          Icons.lightbulb_outline,
          editing.addResearch,
          flat: true,
        ),
        if (!compact)
          circle(
            'Outline',
            Icons.format_list_bulleted,
            editing.outline,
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
            circle('More options', Icons.more_horiz, editing.more, flat: true),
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
          child: DocumentView(
            note,
            d,
            select,
            blocks,
            large: large,
            focus: bodyFocus,
            jump: jump,
            key: ObjectKey(note),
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
