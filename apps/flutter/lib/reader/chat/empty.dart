import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../artwork.dart';
import '../ask_controller.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import 'message.dart';

class EmptyChat extends StatelessWidget {
  const EmptyChat(
    this.chat,
    this.tv, {
    required this.session,
    this.choose,
    super.key,
  });
  final LibrarySession session;
  final VoidCallback? choose;
  final AskController chat;
  final bool tv;
  @override
  Widget build(BuildContext context) {
    final book = chat.bookContext != null ? chat.contextTitle : null;
    final title = chat.mode == 'explain'
        ? 'Explain'
        : book == null
        ? 'Ask about your books'
        : 'Ask about $book';
    final d = displayOf(context);
    final selected = chat.bookContext == null ? null : chat.book;
    final showArt = selected != null && choose != null && !d.short;
    return Center(
      child: SingleChildScrollView(
        padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 10),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            if (chat.selection?['quote'] case final String quote) ...[
              SelectionQuote(quote),
              gap(10),
            ],
            if (showArt) ...[
              Press(
                context.words.notesChooseBook,
                choose!,
                BookCover(
                  session,
                  selected,
                  tv
                      ? 232
                      : d.mobile
                      ? 130
                      : 180,
                  lifted: true,
                ),
                radius: 10,
              ),
              gap(tv ? 24 : 18),
            ],
            text(
              title,
              tv
                  ? 52
                  : d.mobile
                  ? 28
                  : 38,
              book: true,
              align: TextAlign.center,
              height: 1.12,
              lines: 3,
            ),
            if (!d.short) ...[
              gap(10),
              text(
                book == null
                    ? context.words.aiEmptyAnyNote
                    : context.words.aiEmptyBookNote,
                tv ? 24 : 16,
                color: muted,
                align: TextAlign.center,
              ),
              if (choose != null && selected == null)
                FutureBuilder(
                  future: session.home,
                  builder: (context, s) {
                    final candidate = s.data?.askBook;
                    if (candidate == null) return const SizedBox.shrink();
                    return Padding(
                      padding: EdgeInsets.only(top: tv ? 36 : 24),
                      child: Press(
                        context.words.aiAskAboutBook(candidate.title),
                        () => chat.selectBook(candidate),
                        Container(
                          decoration: pane(radius: 18),
                          padding: const EdgeInsets.all(10),
                          constraints: BoxConstraints(maxWidth: tv ? 520 : 360),
                          child: Row(
                            mainAxisSize: MainAxisSize.min,
                            children: [
                              BookCover(session, candidate, tv ? 96 : 58),
                              gap(14),
                              Flexible(
                                child: text(
                                  candidate.title,
                                  tv ? 25 : 16,
                                  lines: 2,
                                  bold: true,
                                ),
                              ),
                              gap(12),
                              Icon(
                                Icons.add_rounded,
                                size: tv ? 30 : 21,
                                color: Tones.of(context).secondary,
                              ),
                              gap(6),
                            ],
                          ),
                        ),
                        radius: 18,
                      ),
                    );
                  },
                ),
            ],
          ],
        ),
      ),
    );
  }
}
