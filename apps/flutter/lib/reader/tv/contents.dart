import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../data/bookmarks.dart';
import '../../data/notes.dart';
import '../../data/reading_settings.dart';
import '../../domain/book_outline.dart';
import '../../domain/study_entry.dart';
import '../../kit.dart';
import '../components.dart' show humanError;
import '../contents/names.dart';
import '../contents/sheet.dart' show ContentsTab;
import '../highlights/passage.dart' show withoutTags;
import '../i18n/language.dart';
import '../past_chapter.dart';
import '../place_store.dart';
import '../reading_session.dart';
import 'panel.dart';

typedef TvPlace = ({
  int section,
  int offset,
  ReadingWay? way,
  PastChapter? review,
});
typedef HasReview = Future<bool> Function(PastChapter chapter);

Future<TvPlace?> showTvContents(
  BuildContext context,
  ReadingSession r,
  Places places, {
  HasReview? reviewed,
  bool ways = true,
}) {
  unawaited(places.refresh());
  return showTvPanel<TvPlace>(
    context,
    (_) => TvContents(r, places, reviewed: reviewed, ways: ways),
  );
}

enum _Held { read, listen, review }

class TvContents extends StatefulWidget {
  const TvContents(
    this.r,
    this.places, {
    this.reviewed,
    this.ways = true,
    super.key,
  });
  final bool ways;
  final HasReview? reviewed;
  final ReadingSession r;
  final Places places;

  @override
  State<TvContents> createState() => _TvContentsState();
}

class _TvContentsState extends State<TvContents> {
  ContentsTab _tab = ContentsTab.contents;
  final _tabs = {
    for (final tab in ContentsTab.values) tab: FocusNode(debugLabel: tab.name),
  };
  late final _rows = {
    for (final tab in ContentsTab.values) tab: FocusNode(debugLabel: 'row'),
  };
  ScrollController? _scroll;
  List<Annotation>? _notes;
  Object? _trouble;

  ReadingSession get r => widget.r;
  BookNames get _names => BookNames(r, context.words);

  @override
  void initState() {
    super.initState();
    unawaited(_load());
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _scroll ??= ScrollController(initialScrollOffset: _start());
  }

  double get _row => 78 * MediaQuery.textScalerOf(context).scale(1);

  double _start() {
    final here = outlineAt(_names.outline, r.section, r.offset);
    return ((here - 4) * _row).clamp(0, double.infinity);
  }

  @override
  void dispose() {
    for (final node in [..._tabs.values, ..._rows.values]) {
      node.dispose();
    }
    _scroll?.dispose();
    super.dispose();
  }

  Future<void> _load() async {
    try {
      final found = await r.notes.all(widget.places.store.book);
      if (!mounted) return;
      setState(() {
        _trouble = null;
        _notes = [
          for (final note in found)
            if (note.quote.trim().isNotEmpty) note,
        ]..sort(_names.inBookOrder);
      });
    } on Object catch (e) {
      if (mounted) setState(() => _trouble = e);
    }
  }

  void _show(ContentsTab next) {
    if (next == _tab) return;
    setState(() => _tab = next);
  }

  void _beside(int by) {
    const all = ContentsTab.values;
    final next = all[(_tab.index + by).clamp(0, all.length - 1)];
    if (next == _tab) return;
    _show(next);
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted) return;
      final row = _rows[next]!;
      (row.context == null ? _tabs[next]! : row).requestFocus();
    });
  }

  void _go(int section, int offset, {ReadingWay? way, PastChapter? review}) =>
      Navigator.pop(context, (
        section: section,
        offset: offset,
        way: way,
        review: review,
      ));

  Future<void> _hold(OutlineEntry row) async {
    final past = r.pastAt(row.section, row.offset);
    final asks = past != null && r.chapters.finishedAt(row.section, row.offset)
        ? widget.reviewed?.call(past)
        : null;
    final chosen = await showTvPanel<_Held>(context, (context) {
      final w = context.words;
      Widget line(_Held what, String name, IconData icon) => TvLine(
        name,
        icon: icon,
        first: what == _Held.read,
        run: () => Navigator.pop(context, what),
      );
      return TvPanel(
        row.title,
        ListView(
          padding: const EdgeInsets.symmetric(horizontal: 12),
          children: [
            line(_Held.read, w.readerHoldRead, Icons.menu_book_outlined),
            line(_Held.listen, w.readerHoldListen, Icons.headphones),
            FutureBuilder(
              future: asks,
              builder: (context, found) => found.data ?? false
                  ? line(_Held.review, w.readerChapterLookBack, Icons.history)
                  : const SizedBox.shrink(),
            ),
          ],
        ),
      );
    }, dims: false);
    if (chosen == null || !mounted) return;
    _go(
      row.section,
      row.offset,
      way: switch (chosen) {
        _Held.read => r.listening ? ReadingWay.page : null,
        _Held.listen => ReadingWay.listen,
        _Held.review => null,
      },
      review: chosen == _Held.review ? past : null,
    );
  }

  @override
  Widget build(BuildContext context) {
    final rtl = Directionality.of(context) == TextDirection.rtl;
    return CallbackShortcuts(
      bindings: {
        const SingleActivator(LogicalKeyboardKey.arrowLeft): () =>
            _beside(rtl ? 1 : -1),
        const SingleActivator(LogicalKeyboardKey.arrowRight): () =>
            _beside(rtl ? -1 : 1),
      },
      child: TvPanel(r.edition.title, below: _heads(context), switch (_tab) {
        ContentsTab.contents => _chapters(context),
        ContentsTab.bookmarks => ListenableBuilder(
          listenable: Listenable.merge([widget.places, r.numbered]),
          builder: (context, _) => _bookmarks(context),
        ),
        ContentsTab.highlights => _highlights(context),
      }),
    );
  }

  Widget _heads(BuildContext context) {
    final w = context.words;
    return Padding(
      padding: const EdgeInsets.fromLTRB(36, 0, 36, 18),
      child: MediaQuery.withClampedTextScaling(
        maxScaleFactor: 1.3,
        child: FittedBox(
          fit: BoxFit.scaleDown,
          alignment: AlignmentDirectional.centerStart,
          child: Row(
            spacing: 8,
            children: [
              for (final (tab, name) in [
                (ContentsTab.contents, w.readerContents),
                (ContentsTab.bookmarks, w.readerBookmarks),
                (ContentsTab.highlights, w.notesKindHighlights),
              ])
                TvHead(
                  name,
                  node: _tabs[tab]!,
                  shown: tab == _tab,
                  show: () => _show(tab),
                ),
            ],
          ),
        ),
      ),
    );
  }

  Widget _list(int count, Widget Function(int i) row) => ListView.builder(
    controller: _tab == ContentsTab.contents ? _scroll : null,
    key: ValueKey(_tab),
    primary: false,
    shrinkWrap: true,
    padding: const EdgeInsets.fromLTRB(12, 0, 12, 30),
    itemCount: count,
    itemBuilder: (_, i) => row(i),
  );

  Widget _chapters(BuildContext context) => ListenableBuilder(
    listenable: Listenable.merge([r, r.numbered]),
    builder: (context, _) {
      final names = _names, rows = names.outline;
      final here = outlineAt(rows, r.section, r.offset);
      return _list(rows.length, (i) {
        final row = rows[i];
        final kept = i == (here < 0 ? 0 : here);
        return TvLine(
          row.title,
          value: names.pageOf(row) ?? names.minutes(rows, row),
          marked: i == here,
          first: kept,
          node: kept ? _rows[ContentsTab.contents] : null,
          inset: 28.0 * row.depth,
          run: () => _go(row.section, row.offset),
          held: widget.ways ? () => unawaited(_hold(row)) : null,
        );
      });
    },
  );

  Widget _bookmarks(BuildContext context) {
    final w = context.words, places = widget.places, names = _names;
    if (places.error != null && places.items.isEmpty) {
      return _again(places.error!, places.refresh);
    }
    final marks = places.ordered(r.edition.chapters);
    if (marks.isEmpty) {
      return places.busy
          ? const SizedBox.shrink()
          : _nothing(w.readerNoBookmarks, w.tvReaderBookmarksHint);
    }
    return _list(marks.length, (i) {
      final (section, mark) = marks[i];
      final chapter = names.chapterAt(section, mark.offset);
      return TvLine(
        names.excerpt(mark.excerpt, chapter),
        key: ValueKey(mark.id),
        serif: true,
        under: chapter,
        value: names.page(section, mark.offset),
        node: i == 0 ? _rows[ContentsTab.bookmarks] : null,
        run: section < 0 ? null : () => _go(section, mark.offset),
        held: () => unawaited(_remove(context, mark, chapter)),
      );
    });
  }

  Future<void> _remove(
    BuildContext context,
    Bookmark mark,
    String chapter,
  ) async {
    final w = context.words;
    final gone = await showTvPanel<bool>(
      context,
      (context) => TvPanel(
        chapter,
        ListView(
          shrinkWrap: true,
          padding: const EdgeInsets.fromLTRB(12, 0, 12, 30),
          children: [
            TvLine(
              w.readerRemoveBookmark,
              icon: Icons.delete_outline,
              first: true,
              run: () => Navigator.pop(context, true),
            ),
            TvLine(
              w.commonCancel,
              icon: Icons.close_rounded,
              run: () => Navigator.pop(context),
            ),
          ],
        ),
      ),
      dims: false,
    );
    if (gone != true || !mounted) return;
    _tabs[ContentsTab.bookmarks]!.requestFocus();
    await widget.places.togglePage([mark], (href: '', offset: 0, excerpt: ''));
  }

  Widget _highlights(BuildContext context) {
    final w = context.words, notes = _notes, names = _names;
    if (notes == null) {
      return _trouble == null
          ? const SizedBox.shrink()
          : _again(_trouble!, _load);
    }
    if (notes.isEmpty) {
      return _nothing(w.notesHighlightsEmptyTitle, w.tvReaderHighlightsHint);
    }
    return _list(notes.length, (i) {
      final note = notes[i];
      final section = note.anchoredHere ? names.section(note.href) : -1;
      final body = withoutTags(notePiece(note.body));
      return TvLine(
        note.quote.trim(),
        key: ValueKey(note.id),
        serif: true,
        under: body.isEmpty ? names.chapterAt(section, note.start) : body,
        value: names.page(section, note.start),
        node: i == 0 ? _rows[ContentsTab.highlights] : null,
        run: section < 0 ? null : () => _go(section, note.start),
      );
    });
  }

  Widget _nothing(String title, String hint) => Padding(
    padding: const EdgeInsets.fromLTRB(72, 44, 72, 72),
    child: Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        text(title, 34, weight: FontWeight.w600, align: TextAlign.center),
        gap(12),
        text(hint, 27, color: muted, align: TextAlign.center),
      ],
    ),
  );

  Widget _again(Object trouble, VoidCallback retry) => ListView(
    shrinkWrap: true,
    padding: const EdgeInsets.fromLTRB(12, 0, 12, 30),
    children: [
      Padding(
        padding: const EdgeInsets.fromLTRB(48, 20, 48, 28),
        child: text(humanError(trouble), 27, color: muted),
      ),
      TvLine(context.words.commonTryAgain, node: _rows[_tab], run: retry),
    ],
  );
}
