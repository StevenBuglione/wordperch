import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../data/new_note.dart';
import '../../kit.dart';
import '../../ui/whole_label.dart';
import '../../ui/wp_glyph.dart';
import '../annotation_editor.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../library_notice.dart';
import '../library_session.dart';
import '../notebook_index.dart';
import '../search/result_tiles.dart';

class CreateNote extends StatefulWidget {
  const CreateNote(
    this.session,
    this.index,
    this.scope,
    this.onSaved,
    this.onOpen, {
    super.key,
  });
  final LibrarySession session;
  final NotebookIndex index;
  final String? scope;
  final ValueChanged<String> onSaved;
  final ValueChanged<CatalogBook> onOpen;
  @override
  State<CreateNote> createState() => _CreateNote();
}

class _CreateNote extends State<CreateNote> {
  late final session = widget.session;
  late Future<List<CatalogBook>> choices = load();
  Timer? timer;
  String term = '';
  CatalogBook? selected;
  Future<NoteStart?>? start;
  Future<List<CatalogBook>> load() async {
    final seen = <String>{};
    final books = <CatalogBook>[];
    if (term.isEmpty) {
      final home = await session.home;
      final available = [?home.featured, ...home.reading, ...home.titles];
      if (widget.scope case final String id) {
        var scoped = available.where((b) => b.id == id).firstOrNull;
        if (scoped == null) {
          try {
            scoped = CatalogBook.fromJson(
              (await session.catalog.details(id))['book']
                  as Map<String, dynamic>,
            );
          } on Object catch (_) {}
        }
        if (scoped != null) books.add(scoped);
      }
      books.addAll(available);
    } else {
      final hits = await session.browse.search(term);
      books.addAll([?hits.top, ...hits.books]);
    }
    return books.where((b) => seen.add(b.id)).toList();
  }

  void change(String value) {
    timer?.cancel();
    term = value.trim();
    timer = Timer(const Duration(milliseconds: 200), reload);
  }

  void reload() => setState(() => choices = load());
  void pick(CatalogBook book) {
    timer?.cancel();
    FocusManager.instance.primaryFocus?.unfocus();
    setState(() {
      selected = book;
      start = noteStart(session.api, session.reader.id, book.id);
    });
  }

  void reset() {
    term = '';
    setState(() {
      selected = null;
      start = null;
      choices = load();
    });
  }

  @override
  void dispose() {
    timer?.cancel();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final book = selected;
    if (book != null) {
      return FutureBuilder(
        future: start,
        builder: (context, snapshot) {
          if (snapshot.connectionState != ConnectionState.done ||
              snapshot.hasError) {
            return Subpage(
              (_) => book.title,
              Column(
                children: [
                  action(w.notesChangeBook, null, reset),
                  Expanded(
                    child: snapshot.hasError
                        ? Notice(
                            humanError(snapshot.error!),
                            retry: () => pick(book),
                          )
                        : const Center(
                            child: CircularProgressIndicator.adaptive(),
                          ),
                  ),
                ],
              ),
            );
          }
          final at = snapshot.data;
          if (at == null) {
            return Subpage.flowing(
              (w) => w.notesChoosePassage,
              (context) => Center(
                child: SingleChildScrollView(
                  padding: flowInsets(context, const EdgeInsets.all(20)),
                  child: Column(
                    mainAxisSize: MainAxisSize.min,
                    spacing: 12,
                    children: [
                      text(w.notesNoTextHere, 17),
                      action(w.notesOpenBook, Icons.menu_book_outlined, () {
                        widget.onOpen(book);
                        Navigator.pop(context, false);
                      }, primary: true),
                      action(w.notesChangeBook, null, reset),
                    ],
                  ),
                ),
              ),
            );
          }
          return AnnotationEditor(
            session.notes,
            forms: widget.index.forms,
            topics: widget.index.catalog.tags,
            sectionBase: at.offset,
            passage: (
              book: book.id,
              href: at.href,
              text: at.quote,
              start: 0,
              end: at.quote.length,
              chapter: at.chapter,
            ),
            onSaved: widget.onSaved,
            changeBook: reset,
            bookTitle: book.title,
          );
        },
      );
    }
    return Subpage.flowing(
      (w) => w.notesChooseBook,
      (context) => Center(
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 700),
          child: ListView(
            padding: flowInsets(
              context,
              const EdgeInsets.fromLTRB(20, 0, 20, 20),
            ),
            children: [
              if (!displayOf(context).short) ...[
                text(
                  w.notesChooseBookIntro,
                  16,
                  color: muted,
                  phone: PhoneText.second,
                ),
                gap(14),
              ],
              TextField(
                onChanged: change,
                decoration: InputDecoration(
                  hintText: hinted(context, w.notesFindBook).$1,
                  hint: hinted(context, w.notesFindBook).$2,
                  prefixIcon: const WpGlyph(Icons.search),
                ),
              ),
              gap(10),
              Pending(
                choices,
                (books) => books.isEmpty
                    ? term.isEmpty
                          ? NoBooks(session)
                          : Notice(w.notesNoBooks)
                    : Column(
                        crossAxisAlignment: CrossAxisAlignment.stretch,
                        spacing: 8,
                        children: [
                          for (final book in books)
                            BookMatch(session, book, () => pick(book)),
                        ],
                      ),
                retry: reload,
              ),
            ],
          ),
        ),
      ),
    );
  }
}
