import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../reader/page_top.dart';
import '../../reader/phone_chrome.dart';
import 'books.dart';
import 'library_page.dart';
import 'pieces.dart';

class FrontAllBooks extends StatelessWidget {
  const FrontAllBooks({this.scroll, super.key});
  final ScrollController? scroll;

  static String _letter(FrontBook book) =>
      book.title.replaceFirst(RegExp('^(The|A) '), '')[0];

  static Map<String, List<FrontBook>> get _groups {
    final sorted = [...frontBooks]
      ..sort(
        (a, b) => a.title
            .replaceFirst(RegExp('^(The|A) '), '')
            .compareTo(b.title.replaceFirst(RegExp('^(The|A) '), '')),
      );
    final groups = <String, List<FrontBook>>{};
    for (final book in sorted) {
      (groups[_letter(book)] ??= []).add(book);
    }
    return groups;
  }

  @override
  Widget build(BuildContext context) => Stack(
    children: [
      ReachTop(
        heading: const LibraryTop('All Books', byTitle: true),
        (context, status) => ListView(
          controller: scroll,
          clipBehavior: Clip.none,
          padding: EdgeInsets.only(
            top: status,
            bottom: PhoneChrome.clearanceOf(context) + 24,
          ),
          children: [
            Padding(
              padding: const EdgeInsets.fromLTRB(pageEdge, 0, pageEdge, 16),
              child: text('5,012 books', 15, color: quiet(context)),
            ),
            for (final MapEntry(:key, :value) in _groups.entries) ...[
              Padding(
                padding: const EdgeInsets.fromLTRB(pageEdge, 6, pageEdge, 4),
                child: text(key, 22, weight: FontWeight.w700),
              ),
              for (final (i, book) in value.indexed)
                Padding(
                  padding: const EdgeInsetsDirectional.only(end: 14),
                  child: BookRowTile(
                    book,
                    trailing: switch (book.state) {
                      Shelved.reading => '${book.percent}%',
                      Shelved.finished => 'Finished',
                      Shelved.unread => spell(book.minutes),
                    },
                    last: i == value.length - 1,
                  ),
                ),
              gap(14),
            ],
          ],
        ),
      ),
      const PositionedDirectional(end: 3, top: 150, child: _LetterRail()),
    ],
  );
}

class _LetterRail extends StatelessWidget {
  const _LetterRail();

  @override
  Widget build(BuildContext context) => Column(
    children: [
      for (final letter in '#ABCDEFGHIJKLMNOPQRSTUVWXYZ'.split(''))
        text(letter, 11, weight: FontWeight.w600, color: gold, height: 1.36),
    ],
  );
}
