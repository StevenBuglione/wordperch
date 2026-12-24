import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import 'books.dart';
import 'jackets.dart';
import 'pieces.dart';

class FrontCovers extends StatelessWidget {
  const FrontCovers({super.key});

  static const _pairs = [
    (wallpaper, 'A page of the book: replaced'),
    (aeneid, 'Same picture on four unrelated books: replaced'),
    (middlemarch, 'Title page: might be the cover, so it stays'),
    (crusoe, 'No cover: designed'),
    (lemon, 'Square: shown whole'),
  ];

  @override
  Widget build(BuildContext context) => ColoredBox(
    color: Tones.of(context).canvas,
    child: ListView(
      padding: const EdgeInsets.fromLTRB(20, 66, 20, 0),
      children: [
        Row(
          children: [
            Expanded(child: text('As it arrives', 17, weight: FontWeight.w600)),
            SizedBox(
              width: 118,
              child: text('As we show it', 17, weight: FontWeight.w600),
            ),
          ],
        ),
        gap(12),
        for (final (book, words) in _pairs)
          Padding(
            padding: const EdgeInsets.only(bottom: 14),
            child: Row(
              crossAxisAlignment: CrossAxisAlignment.end,
              children: [
                SizedBox(width: 90, height: 112, child: _Raw(book)),
                gap(14),
                Expanded(
                  child: text(words, 15, color: quiet(context), height: 1.2),
                ),
                gap(14),
                SizedBox(
                  width: 118,
                  child: Align(
                    alignment: Alignment.bottomLeft,
                    child: SeatedCover(book, 112),
                  ),
                ),
              ],
            ),
          ),
      ],
    ),
  );
}

class _Raw extends StatelessWidget {
  const _Raw(this.book);
  final FrontBook book;

  @override
  Widget build(BuildContext context) {
    final image = JacketScope.face(context, book).image;
    return Align(
      alignment: Alignment.bottomLeft,
      child: image == null
          ? Container(
              width: 75,
              height: 112,
              color: Tones.of(context).ink.withValues(alpha: .14),
            )
          : SizedBox(
              width: 75,
              height: 112,
              child: RawImage(image: image, fit: BoxFit.cover),
            ),
    );
  }
}
