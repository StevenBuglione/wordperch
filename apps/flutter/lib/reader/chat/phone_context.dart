import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../artwork.dart';
import '../ask_controller.dart';
import '../i18n/language.dart';
import '../library_session.dart';

class ChatAttachment extends StatelessWidget {
  const ChatAttachment(this.chat, this.cover, {super.key});
  final AskController chat;
  final Widget? cover;

  static bool shown(AskController chat) =>
      chat.bookContext?['label'] != null ||
      !chat.includeBook && chat.contextTitle != null;

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final tone = Tones.of(context);
    final book = chat.contextTitle!;
    final label = chat.bookContext?['label'] as String?;
    final chapter = chat.bookContext?['upToChapter'] as int?;
    final attached = label != null;
    final action = attached
        ? words.aiRemoveContext(label)
        : words.aiAskAboutBook(book);
    return Padding(
      padding: const EdgeInsetsDirectional.only(start: 10, top: 4),
      child: Row(
        children: [
          SizedBox(
            width: 26,
            height: 38,
            child: Center(
              child: attached && cover != null
                  ? cover
                  : WpGlyph(
                      Icons.menu_book_outlined,
                      size: 20,
                      color: tone.secondary,
                    ),
            ),
          ),
          gap(10),
          Expanded(
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                text(
                  attached ? book : action,
                  15,
                  lines: 1,
                  height: 1.2,
                  tracking: -.1,
                  weight: attached ? FontWeight.w500 : FontWeight.w400,
                  color: attached ? tone.ink : tone.secondary,
                ),
                if (chapter != null && !chat.behind)
                  text(
                    words.tvReaderUpToChapter(chapter),
                    13,
                    lines: 1,
                    height: 1.25,
                    color: tone.secondary,
                  ),
              ],
            ),
          ),
          IconButton(
            tooltip: action,
            onPressed: chat.busy
                ? null
                : attached
                ? chat.removeBook
                : chat.restoreBook,
            icon: WpGlyph(
              attached ? Icons.close : Icons.add_rounded,
              size: attached ? 17 : 22,
              color: tone.secondary,
            ),
          ),
        ],
      ),
    );
  }
}

class PhoneChatWelcome extends StatelessWidget {
  const PhoneChatWelcome(this.chat, this.session, {super.key});
  final AskController chat;
  final LibrarySession session;
  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final book = chat.includeBook ? chat.book : null;
    final quote = chat.selection?['quote'] as String?;
    final writing = MediaQuery.viewInsetsOf(context).bottom > 0;
    return Center(
      child: SingleChildScrollView(
        padding: const EdgeInsets.symmetric(vertical: 12, horizontal: 8),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            if (quote != null)
              text(
                '“$quote”',
                writing ? 19 : 24,
                book: true,
                align: TextAlign.center,
                height: 1.28,
                lines: writing ? 3 : 5,
              )
            else ...[
              if (book != null && !writing) ...[
                BookCover(session, book, 122, lifted: true),
                gap(18),
              ],
              text(
                book?.title ?? words.aiGreeting,
                25,
                bold: true,
                tracking: -.78,
                align: TextAlign.center,
                lines: 3,
                height: 1.15,
              ),
              if (book != null)
                _Hint(words.aiEmptyBookNote)
              else
                FutureBuilder(
                  future: session.home,
                  builder: (context, result) => result.data?.hasBooks == true
                      ? _Hint(words.aiEmptyAnyNote)
                      : const SizedBox.shrink(),
                ),
            ],
          ],
        ),
      ),
    );
  }
}

class _Hint extends StatelessWidget {
  const _Hint(this.message);
  final String message;
  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.only(top: 9),
    child: text(
      message,
      16,
      align: TextAlign.center,
      height: 1.32,
      color: muted,
    ),
  );
}
