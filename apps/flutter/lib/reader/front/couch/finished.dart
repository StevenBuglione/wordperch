import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../../data/catalog.dart';
import '../../../data/discovery.dart';
import '../../../ui/couch/bands.dart';
import '../../../ui/couch/button.dart';
import '../../components.dart';
import '../../finished_parts.dart';
import '../../i18n/language.dart';
import '../../library_session.dart';
import '../../shelves.dart';
import 'hero.dart';
import 'look.dart';
import 'reading_lane.dart';
import 'tales.dart';

typedef NextBook = ({CatalogBook book, String reason});

List<NextBook> nextBooks(
  Details finished, {
  required List<CatalogBook> waiting,
  required List<CatalogBook> titles,
  required String Function(String? series) inSeries,
  required String upNext,
  required String owned,
}) {
  final done = finished.book, author = done.author;
  final series = booksIn(finished.series, 'books');
  final following = series
      .skip(series.indexWhere((book) => book.id == done.id) + 1)
      .where(_unread)
      .firstOrNull;
  final seen = {done.id};
  return [
    for (final NextBook one in [
      if (following != null)
        (book: following, reason: inSeries(finished.series['name'] as String?)),
      if (author != null)
        for (final book in [...waiting, ...titles])
          if (book.author == author) (book: book, reason: author),
      for (final book in waiting) (book: book, reason: upNext),
      for (final book in titles) (book: book, reason: owned),
    ])
      if (_unread(one.book) && seen.add(one.book.id)) one,
  ].take(_most).toList();
}

const _most = 10;

bool _unread(CatalogBook book) =>
    book.status != 'finished' && book.percent < 100;

class CouchFinished extends StatefulWidget {
  const CouchFinished(
    this.session,
    this.details, {
    required this.today,
    required this.rating,
    required this.busy,
    required this.rate,
    required this.start,
    this.trouble,
    super.key,
  });
  final LibrarySession session;
  final Details details;
  final bool today, busy;
  final String? rating, trouble;
  final ValueChanged<String> rate;
  final BookAction start;

  @override
  State<CouchFinished> createState() => _CouchFinishedState();
}

class _CouchFinishedState extends State<CouchFinished> {
  late final Future<Discovery?> _home = _ask();

  static const _icons = {
    'loved': Icons.favorite_border,
    'liked': Icons.thumb_up_outlined,
    'not': Icons.thumb_down_outlined,
  };

  Future<Discovery?> _ask() async {
    try {
      return await widget.session.home;
    } on Object catch (_) {
      return null;
    }
  }

  List<String> _facts(BuildContext context) {
    final words = context.words, details = widget.details;
    final chapters = details.chapters.length;
    final notes = details.notes.where((one) => one['kind'] != 'study').length;
    return [
      if (chapters > 0) words.libraryChapterCount(chapters, chapters),
      if (notes > 0) words.libraryNoteCount(notes, notes),
    ];
  }

  @override
  Widget build(BuildContext context) => CouchPage(
    widget.session,
    widget.details.book,
    FutureBuilder(
      future: _home,
      builder: (context, home) => home.connectionState != ConnectionState.done
          ? const CouchWaiting()
          : _page(context, home.data),
    ),
  );

  Widget _page(BuildContext context, Discovery? home) {
    final words = context.words, book = widget.details.book;
    final next = nextBooks(
      widget.details,
      waiting: home?.upNext ?? const [],
      titles: home?.titles ?? const [],
      inSeries: (name) =>
          name == null ? words.couchNextInSeries : words.couchNextIn(name),
      upNext: words.libraryUpNext,
      owned: words.libraryInYourLibrary,
    );
    return CouchScroll([
      SliverToBoxAdapter(
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            CouchBand(
              child: CouchHeroPage(
                widget.session,
                book,
                height: 742,
                floor: 672,
                coverTop: 84,
                cover: 598,
                tale: BookTale(book),
                mark: Icons.check,
                badge: (_, _) => [
                  widget.today
                      ? words.couchFinishedToday
                      : words.settingsFinished,
                ],
                first: (_, _) => [?book.author],
                second: (context, _) => _facts(context),
                asks: widget.trouble ?? words.couchHowWasIt,
                ways: _ratings(context, first: next.isEmpty),
              ),
            ),
            if (next.isNotEmpty)
              ReadingLane(
                widget.session,
                words.couchReadNext,
                [for (final one in next) one.book],
                memory: 'tv-read-next',
                first: true,
                why: [for (final one in next) one.reason],
                start: widget.start,
                open: (book) => ReaderNavigation.of(
                  context,
                )?.visit?.call(ReaderLocation(['book', book.id], book.title)),
              )
            else
              Padding(
                padding: const EdgeInsets.symmetric(horizontal: CouchSize.edge),
                child: Align(
                  alignment: AlignmentDirectional.centerStart,
                  child: CouchButton(
                    words.libraryFinishedBackHome,
                    null,
                    () => Navigator.of(context).popUntil((r) => r.isFirst),
                  ),
                ),
              ),
          ],
        ),
      ),
    ]);
  }

  Widget _ratings(BuildContext context, {required bool first}) => Row(
    mainAxisSize: MainAxisSize.min,
    spacing: 20,
    children: [
      for (final MapEntry(:key, :value) in ratingNames(context.words).entries)
        Semantics(
          selected: widget.rating == key,
          child: CouchButton(
            value,
            widget.rating == key ? Icons.check : _icons[key],
            () => widget.busy ? null : widget.rate(key),
            first: first && key == 'loved',
          ),
        ),
    ],
  );
}
