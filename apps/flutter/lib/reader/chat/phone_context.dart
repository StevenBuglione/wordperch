import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../artwork.dart';
import '../ask_controller.dart';
import '../i18n/language.dart';
import '../library_session.dart';

class PhoneChatOptions extends StatelessWidget {
  const PhoneChatOptions(this.chat, this.model, {super.key});
  final AskController chat;
  final Widget model;
  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final contextBook = chat.bookContext;
    final label = contextBook?['label'] as String?;
    final chapter = contextBook?['upToChapter'] as int?;
    final book = chat.contextTitle;
    if (label == null && (chat.includeBook || book == null)) {
      return Center(child: model);
    }
    final tone = Tones.of(context);
    final attach = label == null;
    final name = label ?? book!;
    final action = attach
        ? words.aiAskAboutBook(name)
        : words.aiRemoveContext(name);
    final large = MediaQuery.textScalerOf(context).scale(14) > 18;
    return Row(
      children: [
        Expanded(
          child: Row(
            children: [
              gap(5),
              WpGlyph(
                Icons.menu_book_outlined,
                size: 17,
                color: tone.secondary,
              ),
              gap(7),
              Flexible(
                child: Tooltip(
                  message: name,
                  child: chapter == null
                      ? text(
                          name,
                          13,
                          lines: 2,
                          height: 1.15,
                          color: tone.secondary,
                        )
                      : Column(
                          mainAxisSize: MainAxisSize.min,
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [
                            text(
                              book!,
                              13,
                              lines: 1,
                              height: 1.15,
                              weight: FontWeight.w500,
                              color: tone.ink,
                            ),
                            text(
                              words.tvReaderUpToChapter(chapter),
                              13,
                              lines: 2,
                              height: 1.15,
                              color: tone.secondary,
                            ),
                          ],
                        ),
                ),
              ),
              IconButton(
                tooltip: action,
                style: IconButton.styleFrom(
                  minimumSize: const Size.square(44),
                  visualDensity: VisualDensity.standard,
                  tapTargetSize: MaterialTapTargetSize.shrinkWrap,
                ),
                onPressed: chat.busy
                    ? null
                    : attach
                    ? chat.restoreBook
                    : chat.removeBook,
                icon: WpGlyph(
                  attach ? Icons.add_rounded : Icons.close,
                  size: 16,
                  color: tone.ink,
                ),
              ),
            ],
          ),
        ),
        ConstrainedBox(
          constraints: BoxConstraints(maxWidth: large ? 124 : 106),
          child: model,
        ),
      ],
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
