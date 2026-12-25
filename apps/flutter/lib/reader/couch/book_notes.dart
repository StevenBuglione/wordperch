import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart' show ApiFailure;
import '../../data/catalog.dart';
import '../../data/notebook/page_desk.dart';
import '../../domain/notebook/journal.dart';
import '../components.dart';
import '../front/couch/search.dart' show VisitPassage;
import '../i18n/language.dart';
import '../library_session.dart';
import '../notebook/shelf.dart';
import 'book_entries.dart';
import 'cards.dart';
import 'jacket.dart';
import 'notebook_page.dart';
import 'notes.dart';
import 'reading.dart';
import 'rows.dart';
import 'shelved_notes.dart';

Future<void> openBookNotes(
  BuildContext context,
  LibrarySession session,
  CatalogBook book, {
  required VisitPassage visit,
}) => showPage<void>(context, CouchBookNotes(session, book, visit));

final _homes = Expando<_Asked>();

class _Asked {
  _Asked(this.desk) {
    desk.addListener(() => _home = null);
  }
  final PageDesk desk;
  Future<NotebookHome>? _home;

  Future<NotebookHome> get home =>
      _home ??= desk.home().onError<ApiFailure>((error, _) {
        _home = null;
        throw error;
      });
}

const _listed = 100;

Future<bool> bookHasNotes(LibrarySession session, String book) async {
  final desk = session.pages;
  try {
    final home = await (_homes[desk] ??= _Asked(desk)).home;
    if (home.books.any((one) => one.book == book)) return true;
    return home.books.length >= _listed && !(await desk.journal(book)).empty;
  } on ApiFailure catch (_) {
    return false;
  }
}

class CouchBookNotes extends StatefulWidget {
  const CouchBookNotes(this.session, this.book, this.visit, {super.key});
  final LibrarySession session;
  final CatalogBook book;
  final VisitPassage visit;

  @override
  State<CouchBookNotes> createState() => _CouchBookNotesState();
}

class _CouchBookNotesState extends State<CouchBookNotes> {
  late final shelf = NotesShelf(widget.session)..addListener(_changed);
  late final doors = couchDoors(widget.session, widget.visit);
  final _nodes = <String, FocusNode>{};

  @override
  void initState() {
    super.initState();
    shelf.show(now: true);
    unawaited(shelf.openJournal(widget.book.id));
  }

  @override
  void dispose() {
    shelf
      ..removeListener(_changed)
      ..dispose();
    for (final node in _nodes.values) {
      node.dispose();
    }
    super.dispose();
  }

  void _changed() {
    if (mounted) setState(() {});
  }

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final id = widget.book.id;
    final journal = shelf.journal(id);
    final shelved = shelvedBooks(
      shelf.home,
      shelf.cards.catalog,
    ).where((book) => book.id == id).firstOrNull;
    final due = shelf.cards.dueIn(id);
    final rows = [
      if (due.isNotEmpty)
        CouchRow(
          words.pagesWorth,
          () => unawaited(
            showPage<void>(context, CouchCards(widget.session.notebook, due)),
          ),
          detail: due.length == 1
              ? words.pagesWorthOne
              : words.pagesWorthMany(due.length),
          icon: Icons.style_outlined,
          trailing: Icons.chevron_right,
          key: const ValueKey('due'),
        ),
      ...bookEntries(
        context,
        journal: journal,
        notes: shelved?.notes(shelf.cards.catalog) ?? const [],
        open: (page) => unawaited(openCouchPage(context, doors, page)),
        read: (note) => unawaited(openKeptNote(context, doors, note)),
        node: (id) => _nodes.putIfAbsent(
          id,
          () => FocusNode(debugLabel: 'Notes of a book'),
        ),
        write: writeAbout(context, widget.session, id, widget.book.title),
      ),
    ];
    final empty = rows.length == 1;
    final waiting =
        journal == null && !shelf.lost.contains(id) || !shelf.settled;
    return CouchSheet(
      widget.session,
      book: id,
      title: widget.book.title,
      child: waiting
          ? const Center(child: CircularProgressIndicator())
          : empty && shelf.lost.contains(id)
          ? CouchRetry(
              words.pagesUnread,
              () => unawaited(shelf.openJournal(id)),
            )
          : empty
          ? CouchNote(
              words.couchNoNotes,
              words.couchNoNotesHow,
              icon: Icons.bookmark_outline,
            )
          : CouchBeside(
              widget.session,
              id,
              widget.book.title,
              shelved?.count(words) ?? '',
              child: CouchReading([
                for (final (i, row) in rows.indexed)
                  (key: ValueKey(row.key ?? 'row-$i'), child: row),
              ]),
            ),
    );
  }
}
