import 'dart:async';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../data/reader_lookup.dart';
import '../domain/reader_citation.dart';
import '../kit.dart';
import '../ui/wp_glyph.dart';
import 'chapter_name.dart';
import 'components.dart';
import 'find_sheet.dart';
import 'i18n/language.dart';
import 'reading_session.dart';

Future<void> findInBook(
  BuildContext context,
  ReadingSession reader,
  String id, {
  String initial = '',
}) async {
  reader.pause();
  final search = BookSearch(
    reader.lookup(id),
    reader.section,
    reader.offset,
    initial,
  );
  final hit = await (displayOf(context).mobile
      ? showFindSheet(context, reader, search)
      : showPanel<BookHit>(context, _Search(search, reader)));
  if (hit != null && context.mounted) {
    await jumpTo(context, reader, hit.chapter, hit.offset);
  }
}

Future<void> jumpTo(
  BuildContext context,
  ReadingSession r,
  int chapter,
  int offset, {
  ReaderCitation? citation,
}) async {
  if (chapter < 0) {
    toast(context, context.words.clientThatPassageIsNoLongerInThis);
    return;
  }
  final from = (section: r.section, offset: r.offset);
  try {
    await r.load(chapter, offset);
    if (context.mounted) _offerBack(context, r, from);
    if (citation != null && context.mounted && !r.markCitation(citation)) {
      toast(context, context.words.tvReaderCitationChanged);
    }
  } on Object catch (e) {
    if (context.mounted) toast(context, humanError(e));
  }
}

void _offerBack(
  BuildContext context,
  ReadingSession r,
  ({int section, int offset}) from,
) {
  if (displayOf(context).couch ||
      from == (section: r.section, offset: r.offset)) {
    return;
  }
  final words = context.words;
  toast(
    context,
    chapterShort(words, r) ??
        words.readerPagePlace(r.section + 1, r.edition.chapters.length),
    action: (
      label: words.readerBackToPlace,
      tap: () => unawaited(
        r.load(from.section, from.offset).onError<Object>((error, _) {
          if (context.mounted) toast(context, humanError(error));
        }),
      ),
    ),
  );
}

class BookSearch extends ChangeNotifier {
  BookSearch(this.lookup, this.chapter, this.offset, this.initial)
    : field = TextEditingController(text: initial) {
    field.addListener(_changed);
    _changed();
  }
  static const most = 200;

  final ReaderLookup lookup;
  final int chapter, offset;
  final String initial;
  final TextEditingController field;
  final hits = <BookHit>[];
  Timer? _pause;
  StreamSubscription<BookHit>? _request;
  String _words = '';
  bool busy = false;
  Retold? errorSaid;
  String? get error => errorSaid?.call(shownWords);

  String get words => _words;
  bool get asked => _words.length >= 2;

  void _changed() {
    final words = field.text.trim();
    if (words != _words) _begin(words);
  }

  void again() => _begin(_words);

  void _begin(String words) {
    _words = words;
    _pause?.cancel();
    unawaited(_request?.cancel());
    hits.clear();
    errorSaid = null;
    busy = asked;
    notifyListeners();
    if (busy) _pause = Timer(const Duration(milliseconds: 350), _search);
  }

  void _search() {
    _request = lookup
        .search(_words, chapter, offset)
        .listen(
          (hit) {
            hits.add(hit);
            notifyListeners();
          },
          onError: (Object e) {
            errorSaid = (_) => humanError(e);
            busy = false;
            notifyListeners();
          },
          onDone: () {
            busy = false;
            notifyListeners();
          },
          cancelOnError: true,
        );
  }

  String said(ReaderStrings w) =>
      error ??
      switch (hits.length) {
        0 when busy => w.readerFindSearching,
        0 when !asked => w.readerFindRead,
        0 => w.readerFindNone(_words),
        1 => w.thinkingOneMatch,
        most => w.readerFindFirst(most),
        final count => w.thinkingMatches(count),
      };

  @override
  void dispose() {
    _pause?.cancel();
    unawaited(_request?.cancel());
    field.dispose();
    super.dispose();
  }
}

class _Search extends StatefulWidget {
  const _Search(this.search, this.reader);
  final ReadingSession reader;
  final BookSearch search;
  @override
  State<_Search> createState() => _SearchState();
}

class _SearchState extends State<_Search> {
  BookSearch get search => widget.search;

  @override
  void dispose() {
    search.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) =>
      ListenableBuilder(listenable: search, builder: (c, _) => _body(c));

  Widget _body(BuildContext context) {
    final room =
        MediaQuery.sizeOf(context).height -
        MediaQuery.viewInsetsOf(context).bottom;
    return SizedBox(
      height: math.max(180, room * .66),
      child: Column(
        children: [
          Row(
            children: [
              Expanded(
                child: TextField(
                  controller: search.field,
                  autofocus: search.initial.isEmpty,
                  decoration: InputDecoration(
                    labelText: context.words.clientFindInBook,
                    prefixIcon: const WpGlyph(Icons.search),
                  ),
                  textInputAction: TextInputAction.search,
                  onSubmitted: (_) => FocusScope.of(context).unfocus(),
                ),
              ),
              circle(
                context.words.clientCloseSearch,
                Icons.close,
                () => Navigator.pop(context),
                flat: true,
              ),
            ],
          ),
          if (search.busy) const LinearProgressIndicator(),
          gap(12),
          Semantics(
            liveRegion: true,
            child: text(search.said(context.words), 15, color: muted),
          ),
          Expanded(
            child: ListView.builder(
              itemCount: search.hits.length,
              keyboardDismissBehavior: ScrollViewKeyboardDismissBehavior.onDrag,
              itemBuilder: (c, i) {
                final h = search.hits[i], t = h.text;
                return ListTile(
                  contentPadding: const EdgeInsets.symmetric(
                    vertical: 4,
                    horizontal: 8,
                  ),
                  title: text(
                    chapterLine(context.words, widget.reader, (
                          h.chapter,
                          h.offset,
                        )) ??
                        context.words.readerOpeningPages,
                    14,
                    bold: true,
                    color: muted,
                    phone: PhoneText.second,
                  ),
                  subtitle: Text.rich(
                    TextSpan(
                      text: t.before,
                      children: [
                        TextSpan(
                          text: t.match,
                          style: TextStyle(
                            color: Tones.paint(context, gold),
                            fontWeight: FontWeight.w600,
                          ),
                        ),
                        TextSpan(text: t.after),
                      ],
                    ),
                    style: type(
                      17,
                      book: true,
                      height: 1.42,
                      color: Tones.paint(context, white),
                    ),
                  ),
                  onTap: () => Navigator.pop(c, h),
                );
              },
            ),
          ),
        ],
      ),
    );
  }
}
