import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/reader_sheet.dart';
import '../contents/rows.dart';
import '../i18n/language.dart';
import 'heard_book.dart';
import 'heard_words.dart';
import 'recorded_line.dart';

Future<void> showHeardChapters(BuildContext context, HeardBook book) =>
    showReaderSheet<void>(
      context: context,
      backgroundColor: Colors.transparent,
      barrierColor: const Color(0x52000000),
      constraints: const BoxConstraints(maxWidth: 540),
      builder: (_) => _Chapters(book),
    );

class _Chapters extends StatefulWidget {
  const _Chapters(this.book);
  final HeardBook book;

  @override
  State<_Chapters> createState() => _ChaptersState();
}

class _ChaptersState extends State<_Chapters> {
  static const _row = 49.0;
  late final _scroll = ScrollController(
    initialScrollOffset:
        _row * ((widget.book.chapterHere ?? 0) - 4).clamp(0, 9999),
  );

  @override
  void dispose() {
    _scroll.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final words = context.words, book = widget.book;
    final ground = Tones.of(context).raised;
    final silent = [
      ?unheardChaptersIn(context, book.unheard),
      ?book.leftOutIn(words),
    ];
    return FractionallySizedBox(
      heightFactor: .86,
      child: ClipRRect(
        borderRadius: const BorderRadius.vertical(top: Radius.circular(38)),
        child: ColoredBox(
          color: ground,
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              const Center(child: SheetGrip()),
              Padding(
                padding: const EdgeInsets.fromLTRB(28, 14, 28, 12),
                child: text(
                  words.libraryBookChapters,
                  22,
                  bold: true,
                  tracking: -.5,
                ),
              ),
              Expanded(
                child: ListView.separated(
                  controller: _scroll,
                  padding: EdgeInsets.fromLTRB(
                    14,
                    0,
                    14,
                    silent.isNotEmpty
                        ? 0
                        : 24 + MediaQuery.paddingOf(context).bottom,
                  ),
                  itemCount: book.chapters.length,
                  separatorBuilder: (_, _) => const ContentsLine(),
                  itemBuilder: (context, i) => ChapterRow(
                    book.chapterNamed(words, book.chapters[i]),
                    book.playsChapter(i)
                        ? book.lengthOf(words, book.chapters[i])
                        : words.libraryChapterUnheard,
                    () {
                      Navigator.pop(context);
                      unawaited(book.goToChapter(i));
                    },
                    ground: ground,
                    current: i == book.chapterHere,
                    done: i < (book.chapterHere ?? 0),
                    marksDone: true,
                  ),
                ),
              ),
              if (silent.isNotEmpty)
                Padding(
                  padding: EdgeInsets.fromLTRB(
                    28,
                    12,
                    28,
                    16 + MediaQuery.paddingOf(context).bottom,
                  ),
                  child: text(silent.join(' '), 15, color: muted, height: 1.3),
                ),
            ],
          ),
        ),
      ),
    );
  }
}
