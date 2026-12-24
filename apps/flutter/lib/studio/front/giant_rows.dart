import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/whole_words.dart';
import 'books.dart';
import 'jackets.dart';
import 'pieces.dart';

class BesideOrBelow extends StatelessWidget {
  const BesideOrBelow(
    this.picture, {
    required this.child,
    this.gap = 12,
    this.alignment = CrossAxisAlignment.center,
    super.key,
  });
  final Widget picture, child;
  final double gap;
  final CrossAxisAlignment alignment;

  @override
  Widget build(BuildContext context) => giantText(context)
      ? Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          spacing: gap,
          children: [
            picture,
            SizedBox(width: double.infinity, child: child),
          ],
        )
      : Row(
          crossAxisAlignment: alignment,
          spacing: gap,
          children: [
            picture,
            Expanded(child: child),
          ],
        );
}

class GiantBook extends StatelessWidget {
  const GiantBook(this.book, this.note, {this.last = false, super.key});
  final FrontBook book;
  final String note;
  final bool last;

  @override
  Widget build(BuildContext context) => Press(
    book.title,
    () {},
    Container(
      margin: const EdgeInsets.symmetric(horizontal: pageEdge),
      padding: const EdgeInsets.symmetric(vertical: 14),
      decoration: BoxDecoration(
        border: last
            ? null
            : Border(
                bottom: BorderSide(
                  width: .5,
                  color: Tones.of(context).ink.withValues(alpha: .16),
                ),
              ),
      ),
      child: Row(
        spacing: 14,
        children: [
          SeatedCover(book, 96, widest: 64),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                WholeWords(
                  book.title,
                  15,
                  room: pageRoom(context, 78),
                  tracking: -.2,
                ),
                if (note.isNotEmpty) text(note, 13, color: quiet(context)),
              ],
            ),
          ),
        ],
      ),
    ),
    radius: 12,
    grow: false,
  );
}
