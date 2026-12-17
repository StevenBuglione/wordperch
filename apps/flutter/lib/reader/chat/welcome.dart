import 'package:flutter/material.dart';
import '../../domain/study_shortcuts.dart';
import '../../kit.dart';
import '../artwork.dart';
import '../ask_controller.dart';
import '../components.dart';
import '../library_session.dart';
import '../i18n/language.dart';

/// A suggestion only attaches a book after a deliberate choice. Opening
/// Ask or preparing a question never triggers a provider request.
class ReaderWelcome extends StatelessWidget {
  const ReaderWelcome(
    this.chat,
    this.session,
    this.pick,
    this.composer, {
    super.key,
  });
  final AskController chat;
  final LibrarySession session;
  final VoidCallback pick;
  final Widget? composer;
  @override
  Widget build(BuildContext context) {
    final d = displayOf(context), tv = d.couch;
    final words = context.words;
    return FutureBuilder(
      future: session.home,
      builder: (context, snapshot) {
        final book = chat.book ?? snapshot.data?.askBook;
        final selected = chat.bookContext != null;
        final width = tv
            ? 195.0
            : d.h < 700
            ? 78.0
            : d.mobile
            ? 105.0
            : d.split && !d.wide
            ? 168.0
            : d.h >= 900
            ? 141.0
            : 110.0;
        void attach() {
          if (selected || book == null) {
            pick();
          } else {
            chat.selectBook(book);
          }
        }

        void draft(CatchUpAsk task) {
          if (chat.busy || book == null || chat.draft.text.isNotEmpty) return;
          if (!selected) chat.selectBook(book);
          chat.draft.value = TextEditingValue(
            text: task.prompt,
            selection: TextSelection.collapsed(offset: task.prompt.length),
          );
        }

        return Center(
          child: SingleChildScrollView(
            padding: const EdgeInsets.symmetric(vertical: 10),
            child: Column(
              mainAxisSize: MainAxisSize.min,
              children: [
                if (!d.short && book != null) ...[
                  Press(
                    selected ? words.aiAskAboutBook(book.title) : book.title,
                    attach,
                    BookCover(session, book, width / .704, lifted: true),
                    radius: 10,
                  ),
                  gap(d.h < 700 ? 14 : 24),
                ],
                text(
                  book?.title ?? 'Ask about your books',
                  tv
                      ? 64
                      : d.mobile
                      ? 33
                      : d.h < 700
                      ? 38
                      : d.wide
                      ? 55
                      : 46,
                  book: true,
                  align: TextAlign.center,
                  lines: 2,
                  height: 1.1,
                ),
                if (book != null)
                  action(
                    selected ? 'Change book' : words.aiAskAboutBook(book.title),
                    Icons.menu_book_outlined,
                    attach,
                    flat: true,
                    tv: tv,
                    arrow: true,
                    caption: selected
                        ? words.notesChooseBook
                        : book.chapter == null
                        ? 'Ask about this book'
                        : 'Through Chapter ${book.chapter}',
                    tint: muted,
                  )
                else
                  text(
                    words.aiEmptyAnyNote,
                    tv ? 24 : 16,
                    color: muted,
                    align: TextAlign.center,
                  ),
                if (composer != null) ...[gap(18), composer!, gap(12)],
                if (book != null && !d.short)
                  ValueListenableBuilder(
                    valueListenable: chat.draft,
                    builder: (context, value, _) => value.text.isNotEmpty
                        ? const SizedBox.shrink()
                        : Wrap(
                            alignment: WrapAlignment.center,
                            spacing: tv ? 24 : 10,
                            children: [
                              action(
                                'Catch me up',
                                Icons.history,
                                () => draft(CatchUpAsk.recap),
                                tv: tv,
                                flat: true,
                              ),
                              action(
                                'Who’s who',
                                Icons.people_outline,
                                () => draft(CatchUpAsk.cast),
                                tv: tv,
                                flat: true,
                              ),
                            ],
                          ),
                  ),
              ],
            ),
          ),
        );
      },
    );
  }
}
