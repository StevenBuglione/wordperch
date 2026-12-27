import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../domain/study_shortcuts.dart';
import '../../kit.dart';
import '../../ui/whole_label.dart';
import '../../ui/wp_glyph.dart';
import '../ask_controller.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../library_notice.dart';
import '../library_session.dart';
import '../search/result_tiles.dart';
import 'chat_words.dart';
import 'phone_sheet.dart';

typedef ChatChoice = ({CatalogBook? book, String? prompt});

Future<ChatChoice?> chooseChatBook(
  BuildContext context,
  LibrarySession session,
  AskController chat,
) {
  if (!displayOf(context).readerChrome) {
    return showPage<ChatChoice>(context, ChatBookPicker(session));
  }
  return showChatSheet<ChatChoice>(
    context,
    (w) => w.notesChooseBook,
    (scroll) => ChatBookPicker(
      session,
      scroll: scroll,
      selected: chat.book,
      shortcuts: chat.draft.text.isEmpty,
    ),
  );
}

class ChatBookPicker extends StatefulWidget {
  const ChatBookPicker(
    this.session, {
    this.scroll,
    this.selected,
    this.shortcuts = false,
    this.start = '',
    this.fits,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook? selected;
  final ScrollController? scroll;
  final bool shortcuts;
  final String start;
  final bool Function(CatalogBook book)? fits;
  @override
  State<ChatBookPicker> createState() => _ChatBookPicker();
}

class _ChatBookPicker extends State<ChatBookPicker> {
  Timer? debounce;
  late Future<List<CatalogBook>> choices = lookup(query);
  late String query = widget.start;
  late final typed = TextEditingController(text: widget.start);
  CatalogBook? suggested;
  Future<List<CatalogBook>> lookup(String term) async {
    final session = widget.session;
    final books = <CatalogBook>[];
    if (term.isEmpty) {
      final home = await session.home;
      suggested = widget.selected ?? home.askBook;
      books.addAll([
        if (widget.scroll != null) ?suggested,
        ?home.featured,
        ...home.reading,
        ...home.titles,
        ...home.upNext,
      ]);
    } else {
      final hits = await session.browse.search(term);
      books.addAll([?hits.top, ...hits.books]);
    }
    final seen = <String>{};
    final fits = widget.fits;
    return books
        .where((b) => seen.add(b.id) && (fits == null || fits(b)))
        .toList();
  }

  void load() => setState(() => choices = lookup(query));
  @override
  void dispose() {
    debounce?.cancel();
    typed.dispose();
    super.dispose();
  }

  void choose(CatalogBook book, [CatchUpAsk? task]) =>
      Navigator.pop<ChatChoice>(context, (
        book: book,
        prompt: task?.prompt(context.words),
      ));

  Widget results(ScrollController? scroll) {
    final w = context.words;
    return Pending(
      choices,
      (books) => books.isEmpty
          ? query.isEmpty
                ? NoBooks(widget.session)
                : Notice(w.notesNoBooks)
          : ListView.separated(
              controller: scroll,
              padding: EdgeInsets.only(
                bottom: 16 + MediaQuery.paddingOf(context).bottom,
              ),
              keyboardDismissBehavior: ScrollViewKeyboardDismissBehavior.onDrag,
              itemCount: books.length,
              separatorBuilder: (_, _) => gap(6),
              itemBuilder: (context, i) {
                final book = books[i];
                final row = BookMatch(widget.session, book, () => choose(book));
                if (!widget.shortcuts ||
                    i != 0 ||
                    query.isNotEmpty ||
                    suggested?.id != book.id) {
                  return row;
                }
                return Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    row,
                    Wrap(
                      spacing: 8,
                      children: [
                        action(
                          w.studyCatchMeUp,
                          Icons.history,
                          () => choose(book, CatchUpAsk.recap),
                          flat: true,
                        ),
                        action(
                          w.libraryHomeCast,
                          Icons.people_outline,
                          () => choose(book, CatchUpAsk.cast),
                          flat: true,
                        ),
                      ],
                    ),
                    Divider(
                      height: 14,
                      color: Tones.of(context).ink.withValues(alpha: .16),
                      thickness: .6,
                    ),
                  ],
                );
              },
            ),
      retry: load,
    );
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final (plain, whole) = hinted(context, w.notesFindBook);
    final search = TextField(
      controller: typed,
      decoration: InputDecoration(
        hintText: plain,
        hint: whole,
        hintMaxLines: 1,
        prefixIcon: const WpGlyph(Icons.search),
      ),
      onChanged: (value) {
        debounce?.cancel();
        query = value.trim();
        debounce = Timer(const Duration(milliseconds: 200), load);
      },
    );
    final content = Padding(
      padding: EdgeInsets.symmetric(
        horizontal: onPhone(context, UiEdge.page, 18),
      ),
      child: Column(
        children: [
          gap(6),
          search,
          if (widget.selected case final book?)
            Align(
              alignment: AlignmentDirectional.centerStart,
              child: action(
                w.aiRemoveContext(book.title),
                Icons.remove_circle_outline,
                () => Navigator.pop<ChatChoice>(context, (
                  book: null,
                  prompt: null,
                )),
                flat: true,
              ),
            )
          else
            gap(8),
          Expanded(child: results(widget.scroll)),
        ],
      ),
    );
    if (widget.scroll != null) return content;
    return Subpage(
      (w) => w.notesChooseBook,
      Center(
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 740),
          child: content,
        ),
      ),
    );
  }
}
