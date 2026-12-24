import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../domain/note_facts.dart';
import '../../domain/notebook/note_page.dart';
import '../../kit.dart';
import '../i18n/language.dart';
import 'rows.dart';
import 'shelf.dart';
import 'titles.dart';

class NotesSearch extends ChangeNotifier {
  NotesSearch(this.shelf) {
    field.addListener(_typed);
    shelf.addListener(_again);
  }
  final NotesShelf shelf;
  final field = TextEditingController();
  final focus = FocusNode(debugLabel: 'Search notebook');
  Timer? _pause;
  int _turn = 0;
  bool _closed = false;
  bool open = false, looking = false, unread = false;
  String words = '';
  List<PageCard> pages = const [];

  List<NoteFacts> get notes => words.isEmpty ? const [] : shelf.cards.base;

  void _again() {
    if (open && words.isNotEmpty) notifyListeners();
  }

  void _typed() {
    final next = field.text.trim();
    if (next == words) return;
    words = next;
    shelf.cards.query(next);
    _pause?.cancel();
    looking = next.isNotEmpty;
    if (next.isEmpty) {
      _turn++;
      pages = const [];
    } else {
      _pause = Timer(
        const Duration(milliseconds: 220),
        () => unawaited(_look()),
      );
    }
    notifyListeners();
  }

  Future<void> _look() async {
    final turn = ++_turn;
    try {
      final found = await shelf.desk.remote.find(words: words);
      if (_closed || turn != _turn) return;
      pages = found.pages;
      unread = false;
    } on ApiFailure catch (_) {
      if (_closed || turn != _turn) return;
      pages = const [];
      unread = true;
    }
    looking = false;
    notifyListeners();
  }

  void start() {
    open = true;
    notifyListeners();
    focus.requestFocus();
  }

  void stop() {
    open = false;
    focus.unfocus();
    field.clear();
    notifyListeners();
  }

  @override
  void dispose() {
    _closed = true;
    _pause?.cancel();
    shelf.removeListener(_again);
    field.dispose();
    focus.dispose();
    super.dispose();
  }
}

List<Widget> foundNotes(
  BuildContext context,
  NotesSearch search, {
  required ValueChanged<PageCard> page,
  required ValueChanged<NoteFacts> note,
}) {
  final w = context.words;
  final tone = Tones.of(context);
  final notes = search.notes;
  if (search.pages.isEmpty && notes.isEmpty) {
    if (search.looking || search.shelf.cards.loading) return const [];
    return [
      SliverToBoxAdapter(
        child: Padding(
          padding: const EdgeInsets.fromLTRB(36, 90, 36, 0),
          child: Semantics(
            liveRegion: true,
            child: text(
              search.unread ? w.pagesUnread : w.pagesNothing(search.words),
              20,
              height: 1.3,
              align: TextAlign.center,
              color: tone.coverCaption,
            ),
          ),
        ),
      ),
    ];
  }
  return [
    if (search.pages.isNotEmpty) ...[
      SliverToBoxAdapter(child: NotesHeading(w.pagesFoundPages)),
      SliverPadding(
        padding: const EdgeInsets.symmetric(horizontal: UiEdge.page),
        sliver: SliverList.builder(
          itemCount: search.pages.length,
          itemBuilder: (context, i) => PageRow(
            search.pages[i],
            () => page(search.pages[i]),
            detail: search.pages[i].found,
          ),
        ),
      ),
    ],
    if (notes.isNotEmpty) ...[
      SliverToBoxAdapter(child: NotesHeading(w.pagesFoundNotes)),
      SliverPadding(
        padding: const EdgeInsets.symmetric(horizontal: UiEdge.page),
        sliver: SliverList.builder(
          itemCount: notes.length,
          itemBuilder: (context, i) {
            final fact = notes[i];
            final light = fact.category == NoteCategory.highlight;
            return NotesRow(
              name: light ? fact.quote.trim() : fact.brief,
              detail: fact.book,
              icon: light ? Icons.format_quote : Icons.edit_note,
              italic: light,
              run: () => note(fact),
            );
          },
        ),
      ),
    ],
  ];
}

class NotesHeading extends StatelessWidget {
  const NotesHeading(this.label, {super.key});
  final String label;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.fromLTRB(UiEdge.page, 26, UiEdge.page, 8),
    child: Semantics(
      header: true,
      child: text(label, 22, weight: FontWeight.w700, tracking: -.5),
    ),
  );
}

class PageRow extends StatelessWidget {
  const PageRow(this.card, this.run, {this.detail, super.key});
  final PageCard card;
  final VoidCallback run;
  final String? detail;

  @override
  Widget build(BuildContext context) => NotesRow(
    name: pageTitle(context.words, card),
    detail: detail ?? (card.title.trim().isEmpty ? null : card.preview),
    icon: pageIcon(card.kind),
    run: run,
  );
}

IconData pageIcon(PageKind kind) => switch (kind) {
  PageKind.person => Icons.person_outline,
  PageKind.question => Icons.help_outline,
  PageKind.idea => Icons.lightbulb_outline,
  PageKind.story || PageKind.book => Icons.menu_book_outlined,
  PageKind.page => Icons.short_text,
};
