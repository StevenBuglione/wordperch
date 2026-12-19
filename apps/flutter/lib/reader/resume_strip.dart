import 'package:flutter/material.dart';

import '../data/catalog.dart';
import '../kit.dart';
import 'artwork.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'navigation_ask.dart';

class ResumeStrip extends StatelessWidget {
  const ResumeStrip(
    this.session,
    this.read,
    this.openAsk, {
    required this.ask,
    required this.dismiss,
    super.key,
  });
  final LibrarySession session;
  final ValueChanged<CatalogBook> read;
  final void Function(CatalogBook?, String?) openAsk;
  final VoidCallback dismiss;
  final bool ask;
  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: session,
    builder: (_, _) => FutureBuilder(
      future: session.home,
      builder: (context, snapshot) {
        final book = snapshot.data?.askBook;
        if (book == null) return const SizedBox.shrink();
        final words = context.words;
        final resume = words.appResumeBook(book.title);
        return GestureDetector(
          onVerticalDragEnd: (end) {
            if ((end.primaryVelocity ?? 0) > 200) dismiss();
          },
          child: Padding(
            padding: const EdgeInsets.fromLTRB(12, 6, 5, 6),
            child: Row(
              spacing: 8,
              children: [
                Expanded(
                  child: Press(
                    book.title,
                    () => read(book),
                    Row(
                      children: [
                        BookCover(session, book, 43),
                        gap(10),
                        Expanded(
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            children: [
                              text(book.title, 15, bold: true, lines: 1),
                              text(
                                book.chapter != null
                                    ? words.libraryChapter(book.chapter)
                                    : book.percent > 0
                                    ? words.libraryPercentRead(book.percent)
                                    : words.appNowReading,
                                12,
                                color: muted,
                                lines: 1,
                              ),
                              gap(4),
                              LinearProgressIndicator(
                                value: book.percent / 100,
                                minHeight: 2,
                                color: Tones.of(context).ink,
                              ),
                            ],
                          ),
                        ),
                      ],
                    ),
                  ),
                ),
                circle(
                  resume,
                  Icons.play_arrow_outlined,
                  () => read(book),
                  flat: true,
                ),
                if (ask) NavigationAsk(openAsk, book: book),
              ],
            ),
          ),
        );
      },
    ),
  );
}
