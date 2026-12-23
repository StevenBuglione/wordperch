import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../domain/chat_answer.dart';
import '../../domain/chat_shelf.dart' show plainLine;
import '../../kit.dart';
import '../../ui/shimmer.dart';
import '../../ui/wp_glyph.dart';
import '../artwork.dart';
import '../i18n/language.dart';
import '../portrait_dock.dart';
import 'desk.dart';
import 'draft_words.dart';

class ReturnBar extends StatelessWidget {
  const ReturnBar(this.desk, this.open, {super.key});
  final ChatDesk desk;
  final VoidCallback open;

  CatalogBook? get book {
    final thread = desk.chat.thread;
    final id = thread?['book'];
    if (id is! String) return desk.book;
    return CatalogBook.fromJson({
      'id': id,
      'title': thread?['bookTitle'] as String? ?? '',
      'library': '',
    });
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final book = this.book;
    final thread = desk.chat.thread;
    final draft = desk.draftOf(desk.place)?.line;
    final last = desk.chat.messages.lastOrNull;
    final chapter = desk.chapter;
    final title = thread?['title'] as String?;
    final about = book?.title ?? '';
    final name = title != null && title.isNotEmpty
        ? title
        : draft == null || about.isEmpty
        ? w.aiNewChat
        : '${w.aiNewChat} · $about';
    final line = last != null
        ? plainLine(bodyText(last)) ?? about
        : about.isNotEmpty
        ? about
        : chapter == null
        ? ''
        : w.composerChapterName(chapter);
    final large = MediaQuery.textScalerOf(context).scale(1) >= 1.35;
    final caption = desk.answering
        ? Shimmer(text(w.aiChatsWriting, 14, lines: 1, height: 1.16))
        : draft != null
        ? DraftWords(draft, size: 14, height: 1.16)
        : line.isEmpty
        ? null
        : text(
            line,
            14,
            lines: 1,
            height: 1.16,
            color: Tones.of(context).coverCaption,
          );
    return SizedBox(
      height: PortraitDock.height,
      child: Press(
        [
          w.aiChatsReturn(name),
          if (desk.answering) w.aiChatsWriting,
          if (draft != null) '${w.aiChatsDraft}, $draft',
        ].join('. '),
        open,
        Padding(
          padding: const EdgeInsetsDirectional.only(start: 12, end: 14),
          child: Row(
            spacing: 10,
            children: [
              if (book != null)
                BookCover(desk.session, book, 35)
              else
                const SizedBox(
                  width: 26,
                  child: WpGlyph(Icons.chat_bubble_outline, size: 22),
                ),
              Expanded(
                child: Column(
                  mainAxisAlignment: MainAxisAlignment.center,
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    if (!large || draft == null)
                      Flexible(
                        child: text(
                          name,
                          17,
                          weight: FontWeight.w600,
                          lines: 1,
                          height: 1.15,
                          tracking: -.32,
                        ),
                      ),
                    if (caption != null && (!large || draft != null))
                      Flexible(child: caption),
                  ],
                ),
              ),
              WpGlyph(
                Icons.keyboard_arrow_up,
                color: Tones.of(context).ink,
                size: 24,
              ),
            ],
          ),
        ),
        grow: false,
      ),
    );
  }
}
