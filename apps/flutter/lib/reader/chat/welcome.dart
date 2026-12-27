import 'package:material_ui/material_ui.dart';

import '../../domain/study_shortcuts.dart';
import '../../kit.dart';
import '../artwork.dart';
import '../ask_controller.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import 'chat_words.dart';

class ReaderWelcome extends StatelessWidget {
  const ReaderWelcome(
    this.chat,
    this.session,
    this.pick,
    this.composer, {
    this.suggest = true,
    super.key,
  });
  final AskController chat;
  final LibrarySession session;
  final VoidCallback pick;
  final Widget? composer;
  final bool suggest;
  @override
  Widget build(BuildContext context) {
    final d = displayOf(context), tv = d.couch;
    final words = context.words;
    return FutureBuilder(
      future: session.home,
      builder: (context, snapshot) {
        final book = chat.book ?? (suggest ? snapshot.data?.askBook : null);
        final selected = chat.bookContext != null;
        final width = d.h * (tv ? .126 : .111);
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
          final asked = task.prompt(words);
          chat.draft.value = TextEditingValue(
            text: asked,
            selection: TextSelection.collapsed(offset: asked.length),
          );
        }

        return Center(
          child: SingleChildScrollView(
            padding: EdgeInsets.only(
              top: 10,
              bottom: tv
                  ? 72
                  : d.panelLayout &&
                        composer != null &&
                        MediaQuery.textScalerOf(context).scale(17) <= 21
                  ? d.h * (d.narrow ? .07 : .16)
                  : 10,
            ),
            child: Column(
              mainAxisSize: MainAxisSize.min,
              children: [
                if (book != null) ...[
                  Press(
                    selected ? words.aiAskAboutBook(book.title) : book.title,
                    attach,
                    BookCover(
                      session,
                      book,
                      width / .704,
                      lifted: true,
                      cut: CoverCut.whole,
                    ),
                    radius: 10,
                  ),
                  gap(d.h < 700 ? 14 : 24),
                ],
                text(
                  words.aiGreeting,
                  tv
                      ? 40
                      : d.panelLayout
                      ? 28
                      : 32,
                  phone: PhoneText.title,
                  align: TextAlign.center,
                  lines: 2,
                  height: 1.14,
                  tracking: -.85,
                  bold: true,
                ),
                if (book != null)
                  action(
                    selected
                        ? words.notesChangeBook
                        : words.aiAskAboutBook(book.title),
                    null,
                    attach,
                    flat: true,
                    tv: tv,
                    caption: book.title,
                    tint: muted,
                  )
                else if (book == null &&
                    suggest &&
                    snapshot.data?.hasBooks == true)
                  text(
                    words.aiEmptyAnyNote,
                    tv ? 24 : 16,
                    color: muted,
                    align: TextAlign.center,
                    phone: PhoneText.second,
                  ),
                if (composer != null) ...[
                  gap(
                    d.portraitTablet
                        ? 95
                        : d.sidePanels
                        ? (d.h * .22 - 136).clamp(46.0, 95.0)
                        : 46,
                  ),
                  composer!,
                  gap(12),
                ],
                if (book != null)
                  ValueListenableBuilder(
                    valueListenable: chat.draft,
                    builder: (context, value, child) {
                      final reserve = d.sidePanels && composer != null;
                      return Visibility(
                        visible: value.text.isEmpty,
                        maintainSize: reserve,
                        maintainAnimation: reserve,
                        maintainState: reserve,
                        child: child!,
                      );
                    },
                    child: Wrap(
                      alignment: WrapAlignment.center,
                      spacing: tv ? 24 : 10,
                      children: [
                        action(
                          words.composerCatchUp,
                          Icons.history,
                          () => draft(CatchUpAsk.recap),
                          tv: tv,
                          flat: true,
                        ),
                        action(
                          words.aiBookPeople,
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
