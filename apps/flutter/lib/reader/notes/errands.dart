import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/catalog.dart';
import '../../domain/note_facts.dart';
import '../../domain/study_shortcuts.dart';
import '../components.dart';
import '../device_style.dart';
import '../export_page.dart';
import '../i18n/language.dart';
import '../note_handoff.dart';
import '../note_review.dart';
import '../note_suggestions.dart';
import '../notebook_index.dart';
import '../settings/heading.dart';
import '../shelves.dart';
import 'choosing.dart';
import 'create.dart';
import 'existing.dart';
import 'passage_review.dart';
import 'practice.dart';
import 'writing.dart';

typedef NotesWays = ({
  BookAction? read,
  BookAction? details,
  void Function(CatalogBook, String, String?)? visit,
  void Function(CatalogBook, String?)? ask,
});

mixin NotesErrands<T extends StatefulWidget> on State<T>, NotesChoosing<T> {
  TextEditingController get search;
  NotesWays get ways;
  set selected(String? value);
  bool opening = false;
  void refresh();
  void select(Json item, {SavedTarget? expected});
  void link(Json other);

  @override
  Future<void> route(
    Json n, {
    bool ask = false,
    String? question,
    BuildContext? from,
  }) async {
    final id = n['bookId'] as String?;
    if (opening || id == null) return;
    if (!ask && n['placement'] == 'review') {
      if (!display) await open(n);
      return;
    }
    setState(() => opening = true);
    try {
      final book = CatalogBook.fromJson(
        (await session.catalog.details(id))['book'] as Json,
      );
      if (!mounted || book.id != id) return;
      if (from != null) {
        if (!from.mounted || ModalRoute.isCurrentOf(from) != true) return;
      } else if (!TickerMode.valuesOf(context).enabled) {
        return;
      }
      final href = anchoredElsewhere(n) ? null : n['href'] as String?;
      if (ask) {
        ways.ask?.call(book, question);
      } else if (href != null) {
        ways.visit?.call(book, href, n['quote'] as String?);
      } else {
        ways.details?.call(book);
      }
    } on Object catch (e) {
      if (mounted) toast(context, humanError(e));
    } finally {
      if (mounted) setState(() => opening = false);
    }
  }

  Future<void> createNote() async {
    if (display || opening) return;
    CatalogBook? read;
    String? id;
    final saved = await showWriting(
      context,
      CreateNote(
        session,
        index,
        index.exportBook,
        (v) => id = v,
        (book) => read = book,
      ),
    );
    if (!mounted) return;
    if (read != null) ways.read?.call(read!);
    if (saved == true && id != null) {
      search.clear();
      index.narrow(NoteFilter.all, null);
      index.query('');
      if (session.notes.queue?.contains(id!) != true) {
        session.refresh();
      }
      select({'id': id});
    }
  }

  Future<void> tool(String choice) async {
    final repo = session.notebook;
    if (choice == 'select') {
      setState(() {
        chosen = {};
        expanded = false;
      });
      return;
    }
    if (choice == 'stop') {
      setState(() => chosen = null);
      return;
    }
    if (choice == 'suggest') return suggest();
    if (choice == 'reload') {
      refresh();
      return;
    }
    final style = StyleScope.of(context);
    if (choice == 'compactNotes' || choice == 'connections') {
      style?.change(
        (s) => s.setChrome(
          s.chrome.change(
            choice,
            !s.chrome.enabled(choice, fallback: choice == 'connections'),
          ),
        ),
      );
      return;
    }
    if (NoteOrder.values.any((v) => v.name == choice)) {
      final name = choice.toUpperCase();
      setState(() => index.order = NoteOrder.parse(name));
      style?.change((s) => s.setChrome(s.chrome.change('noteOrder', name)));
      return;
    }
    if (choice == 'export' && !display) {
      final id = index.exportBook;
      if (index.book != null && id == null) return;
      await openPreference<void>(
        context,
        ExportPage(session.api, book: id, title: index.book),
        location: const ReaderLocation(['export'], 'Export'),
      );
      return;
    }
    if (choice == 'review' || choice == 'practice') {
      await index.load(all: true);
      if (!mounted) return;
      if (index.error != null || index.more) {
        toast(context, context.words.clientStillLoadingYourCardsTryAgainIn);
        return;
      }
    }
    if (choice == 'practice') {
      if (index.visible.isEmpty) return;
      final next = await showPage<Json>(
        context,
        PracticeNotes(index.visible),
        overAll: true,
      );
      if (mounted && next != null) link(next);
      return;
    }
    final page = switch (choice) {
      'review' => CardRound(repo, index.due),
      'suggestions' => NoteSuggestions(repo, fromNotebook: true),
      _ => Drafts(session.notes),
    };
    await showPage<void>(
      context,
      page,
      location: choice == 'suggestions'
          ? const ReaderLocation(['note-suggestions'], 'Suggestions')
          : null,
      overAll: choice == 'review',
    );
    if (mounted) session.refresh();
  }

  Future<void> open(
    Json item, {
    SavedTarget? expected,
    bool history = false,
  }) async {
    if (opening) return;
    setState(() => selected = item['id'] as String);
    final book = item['bookId'] as String?;
    if (book == null || display) return;
    if (item['placement'] == 'review') {
      await showPage<void>(
        context,
        PassageReview(session.notebook, book: book),
        location: ReaderLocation(['place-notes', book], 'Place notes'),
      );
      if (mounted) session.refresh();
      return;
    }
    setState(() => opening = true);
    Json? next;
    try {
      next = await editExistingNote(
        context,
        session,
        index,
        item,
        expected: expected,
        history: history,
      );
    } on Object catch (e) {
      if (mounted) toast(context, humanError(e));
    } finally {
      if (mounted) setState(() => opening = false);
    }
    if (mounted && next != null) await open(next);
  }
}
