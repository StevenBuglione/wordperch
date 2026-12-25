import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../data/bookmarks.dart';
import '../../data/notes.dart';
import '../../domain/book_outline.dart';
import '../../domain/study_entry.dart';
import '../../kit.dart';
import '../components.dart' show humanError;
import '../contents/names.dart';
import '../contents/sheet.dart' show ContentsTab;
import '../highlights/passage.dart' show withoutTags;
import '../i18n/language.dart';
import '../place_store.dart';
import '../reading_session.dart';
import 'panel.dart';

typedef TvPlace = (int section, int offset);

Future<TvPlace?> showTvContents(
  BuildContext context,
  ReadingSession r,
  Places places,
) {
  unawaited(places.refresh());
  return showTvPanel<TvPlace>(context, (_) => TvContents(r, places));
}

class TvContents extends StatefulWidget {
  const TvContents(this.r, this.places, {super.key});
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

  void _go(int section, int offset) =>
      Navigator.pop(context, (section, offset));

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
    padding: const EdgeInsets.fromLTRB(12, 0, 12, 36),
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
          padding: const EdgeInsets.symmetric(horizontal: 12),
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
    padding: const EdgeInsets.symmetric(horizontal: 72),
    child: Column(
      mainAxisAlignment: MainAxisAlignment.center,
      children: [
        text(title, 34, weight: FontWeight.w600, align: TextAlign.center),
        gap(12),
        text(hint, 27, color: muted, align: TextAlign.center),
        gap(120),
      ],
    ),
  );

  Widget _again(Object trouble, VoidCallback retry) => ListView(
    padding: const EdgeInsets.symmetric(horizontal: 12),
    children: [
      Padding(
        padding: const EdgeInsets.fromLTRB(48, 20, 48, 28),
        child: text(humanError(trouble), 27, color: muted),
      ),
      TvLine(context.words.commonTryAgain, node: _rows[_tab], run: retry),
    ],
  );
}

class TvHead extends StatefulWidget {
  const TvHead(
    this.name, {
    required this.node,
    required this.shown,
    required this.show,
    super.key,
  });
  final String name;
  final FocusNode node;
  final bool shown;
  final VoidCallback show;

  @override
  State<TvHead> createState() => _TvHeadState();
}

class _TvHeadState extends State<TvHead> {
  bool _focused = false;

  @override
  Widget build(BuildContext context) => Semantics(
    button: true,
    selected: widget.shown,
    label: widget.name,
    excludeSemantics: true,
    onTap: widget.show,
    child: Focus(
      focusNode: widget.node,
      onFocusChange: (focused) {
        setState(() => _focused = focused);
        if (focused) widget.show();
      },
      child: GestureDetector(
        onTap: widget.show,
        child: AnimatedContainer(
          duration: motion(context, 110),
          height: 60,
          padding: const EdgeInsets.symmetric(horizontal: 26),
          decoration: ShapeDecoration(
            shape: const StadiumBorder(),
            color: _focused
                ? Colors.white
                : widget.shown
                ? const Color(0x2effffff)
                : const Color(0x00ffffff),
          ),
          child: Center(
            child: text(
              widget.name,
              27,
              weight: FontWeight.w600,
              lines: 1,
              color: _focused ? Colors.black : white,
            ),
          ),
        ),
      ),
    ),
  );
}
