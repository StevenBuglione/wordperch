import 'package:material_ui/material_ui.dart';

import '../../domain/chat_attachment.dart';
import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../library_session.dart';
import 'copy.dart';

class CoverThumb extends StatelessWidget {
  const CoverThumb(this.session, this.book, this.height, {super.key});
  final LibrarySession session;
  final String book;
  final double height;

  @override
  Widget build(BuildContext context) => ClipRRect(
    borderRadius: BorderRadius.circular(height * .11),
    child: SizedBox(
      width: height * .68,
      height: height,
      child: FutureBuilder(
        future: session.cover(book),
        builder: (context, cover) => cover.data == null
            ? ColoredBox(
                color: Tones.of(context).control,
                child: WpGlyph(
                  Icons.menu_book_outlined,
                  size: height * .42,
                  color: Tones.of(context).secondary,
                ),
              )
            : Image(
                image: ResizeImage(
                  cover.data!,
                  height: (height * 3).round(),
                  policy: ResizeImagePolicy.fit,
                ),
                fit: BoxFit.cover,
                gaplessPlayback: true,
              ),
      ),
    ),
  );
}

class QuoteMark extends StatelessWidget {
  const QuoteMark(this.size, this.color, {super.key});
  final double size;
  final Color color;

  @override
  Widget build(BuildContext context) => ExcludeSemantics(
    child: SizedBox(
      width: size,
      height: size,
      child: OverflowBox(
        maxHeight: size * 3,
        child: Transform.translate(
          offset: Offset(0, size * .46),
          child: Text(
            '“',
            textScaler: TextScaler.noScaling,
            style: type(
              size * 2,
              book: true,
              weight: FontWeight.w600,
              color: color,
              height: 1,
            ),
          ),
        ),
      ),
    ),
  );
}

class ContextChip extends StatelessWidget {
  const ContextChip({
    required this.title,
    required this.remove,
    this.scope,
    this.leading,
    this.serif = false,
    super.key,
  });
  final String title;
  final String? scope;
  final Widget? leading;
  final bool serif;
  final VoidCallback? remove;

  static double heightOf(BuildContext context) =>
      14 + MediaQuery.textScalerOf(context).scale(15) * 1.5;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    return Container(
      height: heightOf(context),
      constraints: const BoxConstraints(maxWidth: 262),
      decoration: BoxDecoration(
        color: tone.ink.withValues(alpha: tone == Tones.paper ? .07 : .11),
        borderRadius: BorderRadius.circular(13),
      ),
      padding: EdgeInsetsDirectional.only(
        start: leading == null ? 12 : 6,
        end: remove == null ? 12 : 0,
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          if (leading case final mark?) ...[mark, gap(8)],
          Flexible(
            child: text(
              title,
              serif ? 16 : 15,
              book: serif,
              weight: serif ? FontWeight.w400 : FontWeight.w500,
              tracking: serif ? 0 : -.2,
              lines: 1,
            ),
          ),
          if (scope case final note?) ...[
            gap(7),
            text(note, 14, color: muted, lines: 1, tracking: -.1),
          ],
          if (remove case final run?)
            Semantics(
              button: true,
              label: ChatCopy.remove(title),
              excludeSemantics: true,
              child: GestureDetector(
                behavior: HitTestBehavior.opaque,
                onTap: run,
                child: SizedBox(
                  width: 34,
                  height: double.infinity,
                  child: Center(
                    child: WpGlyph(
                      Icons.close_rounded,
                      size: 14,
                      color: tone.secondary,
                    ),
                  ),
                ),
              ),
            ),
        ],
      ),
    );
  }
}

class AttachmentChip extends StatelessWidget {
  const AttachmentChip(this.item, this.session, {this.remove, super.key});
  final ChatAttachment item;
  final LibrarySession session;
  final VoidCallback? remove;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    Widget mark(IconData icon) => Padding(
      padding: const EdgeInsetsDirectional.only(start: 5),
      child: WpGlyph(icon, size: 17, color: tone.secondary),
    );
    return ContextChip(
      title: item.kind == AttachmentKind.paste ? ChatCopy.pasted : item.title,
      scope: item.kind == AttachmentKind.paste
          ? ChatCopy.pastedWords(item.wordCount)
          : item.scope,
      serif: item.quoted,
      remove: remove,
      leading: switch (item.kind) {
        AttachmentKind.passage => Padding(
          padding: const EdgeInsetsDirectional.only(start: 5),
          child: QuoteMark(16, tone.secondary),
        ),
        AttachmentKind.highlight => mark(Icons.highlight_outlined),
        AttachmentKind.paste => mark(Icons.short_text_rounded),
        AttachmentKind.photo => mark(Icons.image_outlined),
        AttachmentKind.file => mark(Icons.folder_outlined),
        AttachmentKind.book =>
          item.book == null
              ? mark(Icons.menu_book_outlined)
              : CoverThumb(session, item.book!, 26),
      },
    );
  }
}
