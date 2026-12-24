import 'dart:async';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart' show Json;
import '../../data/bookmarks.dart';
import '../../data/notes.dart';
import '../../data/reading_settings.dart' show ReadingWay;
import '../../domain/book_outline.dart';
import '../../domain/study_entry.dart';
import '../../kit.dart';
import '../../ui/haptics.dart';
import '../../ui/notice_room.dart';
import '../../ui/reader_segments.dart';
import '../../ui/reader_sheet.dart';
import '../../ui/wp_glyph.dart';
import '../chapter_end.dart';
import '../highlights/passage.dart' show withoutTags;
import '../i18n/language.dart';
import '../place_store.dart';
import '../plugins/views.dart';
import '../reading_session.dart';
import '../themes/controls.dart';
import 'panel.dart';
import 'rows.dart';
import 'undo.dart';

enum ContentsTab { contents, bookmarks, highlights }

typedef ContentsActs = ({
  VoidCallback? about,
  Future<bool> Function(BuildContext context, Annotation note)? write,
  ContentsReview? review,
});

typedef ContentsReview = ({
  Future<bool> Function(int chapter) found,
  Future<ReviewEnd?> Function(BuildContext context, int chapter) open,
});

typedef ContentsPlace = (int section, int offset, ReadingWay? way);

Future<ContentsPlace?> showContents(
  BuildContext context,
  ReadingSession r,
  Places places, {
  required bool offline,
  required ContentsTab tab,
  required ContentsActs acts,
}) => showReaderSheet<ContentsPlace>(
  context: context,
  backgroundColor: Colors.transparent,
  barrierColor: const Color(0x52000000),
  constraints: const BoxConstraints(maxWidth: 540),
  builder: (_) => ContentsSheet(r, places, tab, acts, offline: offline),
);

class ContentsSheet extends StatefulWidget {
  const ContentsSheet(
    this.r,
    this.places,
    this.tab,
    this.acts, {
    required this.offline,
    super.key,
  });
  final ReadingSession r;
  final Places places;
  final ContentsTab tab;
  final ContentsActs acts;
  final bool offline;

  @override
  State<ContentsSheet> createState() => _ContentsSheetState();
}

class _ContentsSheetState extends State<ContentsSheet> {
  late ContentsTab tab = widget.tab;
  final _opened = ValueNotifier<Object?>(null);
  final _here = GlobalKey();
  final _undo = UndoDelete();
  final _leaving = <String>{};
  final _reviews = <int, Future<bool>>{};
  final _scrolls = {
    for (final tab in ContentsTab.values) tab: ScrollController(),
  };
  List<Annotation>? _notes;
  Object? _trouble;

  ReadingSession get r => widget.r;

  @override
  void initState() {
    super.initState();
    unawaited(_load());
    WidgetsBinding.instance.addPostFrameCallback((_) => _showHere());
  }

  @override
  void dispose() {
    _undo.dispose();
    _opened.dispose();
    for (final scroll in _scrolls.values) {
      scroll.dispose();
    }
    super.dispose();
  }

  void _showHere() {
    final row = _here.currentContext;
    if (row != null) {
      Scrollable.ensureVisible(row, alignment: .4).ignore();
      return;
    }
    final scroll = _scrolls[ContentsTab.contents]!;
    final rows = _outline, at = outlineAt(rows, r.section, r.offset);
    if (!scroll.hasClients || at < 1) return;
    final all = scroll.position;
    final share = at / rows.length;
    scroll.jumpTo(
      ((all.maxScrollExtent + all.viewportDimension) * share -
              all.viewportDimension * .4)
          .clamp(0, all.maxScrollExtent),
    );
    WidgetsBinding.instance.addPostFrameCallback((_) {
      final near = _here.currentContext;
      if (near != null) Scrollable.ensureVisible(near, alignment: .4).ignore();
    });
  }

  Future<void> _load() async {
    try {
      final found = await r.notes.all(widget.places.store.book);
      if (!mounted) return;
      setState(() {
        _trouble = null;
        _notes = [
          for (final note in found)
            if (note.quote.trim().isNotEmpty && !_leaving.contains(note.id))
              note,
        ]..sort(_inBookOrder);
      });
    } on Object catch (e) {
      if (mounted) setState(() => _trouble = e);
    }
  }

  int _section(String href) => r.edition.chapters.indexOf(href);

  int _inBookOrder(Annotation a, Annotation b) {
    final by = _section(a.href).compareTo(_section(b.href));
    return by == 0 ? a.start.compareTo(b.start) : by;
  }

  void _removeNote(BuildContext context, Annotation note) {
    _undo.settle();
    _leaving.add(note.id);
    setState(() => _notes = [..._notes!]..remove(note));
    r.setAside(note, aside: true);
    _undo.offer(
      context,
      context.words.readerHighlightDeleted,
      undo: () {
        r.setAside(note, aside: false);
        if (mounted) _putBack(note);
      },
      finish: () async {
        try {
          await r.notes.remove(note);
          await r.refreshMarks();
        } on Object {
          r.setAside(note, aside: false);
          if (mounted) _putBack(note);
          rethrow;
        }
      },
    );
  }

  void _putBack(Annotation note) => setState(() {
    _leaving.remove(note.id);
    _notes = [..._notes!, note]..sort(_inBookOrder);
  });

  void _removePlace(BuildContext context, Bookmark mark) {
    _undo.settle();
    widget.places.setAside(mark);
    _undo.offer(
      context,
      context.words.readerBookmarkDeleted,
      undo: widget.places.bringBack,
      finish: widget.places.letGo,
    );
  }

  Future<void> _write(Annotation note) async {
    if (await widget.acts.write!(context, note)) {
      await _load();
      await r.refreshMarks();
    }
  }

  String _title(int section) {
    final raw = _facts(section)?['title'];
    return raw is String && raw.trim().isNotEmpty
        ? raw.trim()
        : context.words.libraryChapter(section + 1);
  }

  String _words(String excerpt, String title) {
    final lines = excerpt.trim().split(RegExp(r'\s*\n\s*'));
    final titled =
        lines.length > 1 && lines.first.toLowerCase() == title.toLowerCase();
    return lines.skip(titled ? 1 : 0).join(' ');
  }

  String? _page(int section, int offset) =>
      section < 0 ? null : r.numbered.pageOf(section, offset)?.toString();

  List<OutlineEntry> get _outline {
    final named = outlineOf(r.contents, r.edition.chapters);
    if (named.isNotEmpty) return named;
    return [
      for (var i = 0; i < r.edition.chapters.length; i++)
        (
          title: _title(i),
          depth: outlineDepth(_facts(i)?['depth']),
          section: i,
          offset: 0,
        ),
    ];
  }

  String _chapterAt(int section, int offset) {
    if (section < 0) return context.words.clientEarlierEdition;
    final rows = _outline, at = outlineAt(rows, section, offset);
    return at < 0 ? _title(section) : rows[at].title;
  }

  Json? _facts(int section) => r.sections
      .where((part) => part['href'] == r.edition.chapters[section])
      .firstOrNull;

  Color _ground(BuildContext context) =>
      ReadingPanel.groundOf(r, context, Tones.of(context));

  void _go(int section, int offset, [ReadingWay? way]) =>
      Navigator.pop(context, (section, offset, way));

  @override
  Widget build(BuildContext context) {
    final height = MediaQuery.sizeOf(context).height;
    final natural = 150.0 + 49 * _outline.length;
    return ReadingPanel(
      r,
      height: natural.clamp(height * .6, height * .84),
      child: Builder(
        builder: (context) => Column(
          children: [
            _heading(context),
            _tabs(context),
            Expanded(
              child: Stack(
                fit: StackFit.expand,
                children: _parts([
                  _chapters(context),
                  ListenableBuilder(
                    listenable: Listenable.merge([widget.places, r.numbered]),
                    builder: (context, _) => _bookmarks(context),
                  ),
                  _highlights(context),
                ]),
              ),
            ),
          ],
        ),
      ),
    );
  }

  List<Widget> _parts(List<Widget> all) => [
    for (final (i, part) in all.indexed)
      Offstage(
        offstage: i != tab.index,
        child: TickerMode(
          enabled: i == tab.index,
          child: ExcludeFocus(excluding: i != tab.index, child: part),
        ),
      ),
  ];

  Widget _tabs(BuildContext context) {
    final light = Tones.of(context) == Tones.paper;
    return Padding(
      padding: const EdgeInsets.fromLTRB(18, 0, 18, 8),
      child: ReaderSegments<ContentsTab>(
        values: {
          ContentsTab.contents: context.words.readerContents,
          ContentsTab.bookmarks: context.words.readerBookmarks,
          ContentsTab.highlights: context.words.notesKindHighlights,
        },
        selected: tab,
        rail: light ? const Color(0x12000000) : null,
        thumb: light ? Colors.white : null,
        choose: (next) {
          Haptics.selection();
          _opened.value = null;
          setState(() => tab = next);
        },
      ),
    );
  }

  Widget _heading(BuildContext context) {
    final w = context.words, about = widget.acts.about;
    final title = MediaQuery.withClampedTextScaling(
      maxScaleFactor: 1.35,
      child: Row(
        children: [
          Flexible(
            child: text(
              r.edition.title,
              20,
              bold: true,
              tracking: -.45,
              lines: 1,
            ),
          ),
          if (about != null)
            Padding(
              padding: const EdgeInsetsDirectional.only(start: 3, top: 1),
              child: WpGlyph(
                Icons.chevron_right,
                size: 18,
                color: Tones.of(context).secondary,
              ),
            ),
        ],
      ),
    );
    return Padding(
      padding: const EdgeInsets.fromLTRB(24, 14, 14, 10),
      child: Row(
        spacing: 10,
        children: [
          Expanded(
            child: about == null
                ? Semantics(header: true, child: title)
                : Press(
                    '${r.edition.title}, ${w.readerAboutBook}',
                    () {
                      Navigator.pop(context);
                      about();
                    },
                    ConstrainedBox(
                      constraints: const BoxConstraints(minHeight: 44),
                      child: title,
                    ),
                    radius: UiCorner.cell,
                    grow: false,
                  ),
          ),
          RoundTool(
            w.commonClose,
            Icons.close_rounded,
            () => Navigator.pop(context),
          ),
        ],
      ),
    );
  }

  Widget _list(
    ContentsTab of,
    int count,
    Widget Function(int i) row, {
    Set<int> plain = const {},
  }) => NoticeRoom(
    _undo.room,
    child: ListView.separated(
      controller: _scrolls[of],
      padding: EdgeInsets.fromLTRB(
        10,
        2,
        10,
        math.max(24, MediaQuery.viewPaddingOf(context).bottom),
      ),
      itemCount: count,
      separatorBuilder: (_, i) =>
          plain.contains(i) ? const SizedBox(height: 1) : const ContentsLine(),
      itemBuilder: (_, i) => row(i),
    ),
  );

  ChapterReview? _review(List<OutlineEntry> rows, int i) {
    final review = widget.acts.review, section = rows[i].section;
    final href = r.edition.chapters[section], number = r.chapter(href);
    if (review == null || number == null || !r.completed.contains(href)) {
      return null;
    }
    if (i > 0 && rows[i - 1].section == section) return null;
    return (
      found: () => _reviews[number] ??= review.found(number),
      open: () => unawaited(_lookBack(review, number)),
    );
  }

  Future<void> _lookBack(ContentsReview review, int number) async {
    final end = await review.open(context, number);
    if (end == null || !mounted) return;
    final place = end.passage;
    if (place == null) {
      return r.listening
          ? _go(r.section, r.offset, ReadingWay.page)
          : Navigator.pop(context);
    }
    final section = _section(place.$1);
    if (section >= 0) _go(section, place.$2);
  }

  Widget _chapters(BuildContext context) => ListenableBuilder(
    listenable: Listenable.merge([r, r.numbered]),
    builder: (context, _) {
      final rows = _outline, here = outlineAt(rows, r.section, r.offset);
      final extra = widget.offline ? 0 : 1;
      return _list(ContentsTab.contents, rows.length + extra, (i) {
        if (i == rows.length) return _plugins();
        final row = rows[i];
        return ChapterRow(
          row.title,
          _pageOf(row) ?? _minutes(context, rows, row),
          () => _go(row.section, row.offset),
          read: () => _go(
            row.section,
            row.offset,
            r.listening ? ReadingWay.page : null,
          ),
          listen: () => _go(row.section, row.offset, ReadingWay.listen),
          ground: _ground(context),
          review: _review(rows, i),
          current: i == here,
          depth: row.depth,
          done: r.completed.contains(r.edition.chapters[row.section]),
          key: i == here ? _here : null,
        );
      }, plain: {here, here - 1, rows.length - 1});
    },
  );

  String? _pageOf(OutlineEntry row) => row.offset == 0
      ? r.numbered.numbers?.firstOf(row.section).toString()
      : _page(row.section, row.offset);

  String? _minutes(
    BuildContext context,
    List<OutlineEntry> rows,
    OutlineEntry row,
  ) {
    if (r.numbered.numbers != null || r.listening) return null;
    if (rows.where((other) => other.section == row.section).length > 1) {
      return null;
    }
    final time = r.look.pace.section(_facts(row.section));
    return time == null ? null : context.words.libraryMinutesShort(time);
  }

  Widget _plugins() => PluginSurface(
    PluginViews(
      widget.places.store.api,
      PluginSlot.reader,
      book: widget.places.store.book,
      href: r.href,
    ),
  );

  Widget _again(VoidCallback retry) => Center(
    child: TextButton(
      onPressed: retry,
      child: Text(context.words.commonTryAgain),
    ),
  );

  Widget _bookmarks(BuildContext context) {
    final w = context.words, places = widget.places;
    if (places.error != null && places.items.isEmpty) {
      return _again(places.refresh);
    }
    final marks = places.ordered(r.edition.chapters);
    if (marks.isEmpty) {
      if (places.busy) return const SizedBox.shrink();
      return ContentsEmpty(
        Icons.bookmark_border,
        w.readerNoBookmarks,
        w.readerContentsBookmarksHint,
      );
    }
    return _list(ContentsTab.bookmarks, marks.length, (i) {
      final (section, mark) = marks[i];
      return PlaceRow(
        (
          id: mark.id,
          quote: _words(mark.excerpt, _chapterAt(section, mark.offset)),
          note: null,
          chapter: _chapterAt(section, mark.offset),
          page: _page(section, mark.offset),
          marked: false,
          open: section < 0 ? null : () => _go(section, mark.offset),
          write: null,
          remove: () => _removePlace(context, mark),
        ),
        _opened,
        _ground(context),
        key: ValueKey(mark.id),
      );
    });
  }

  Widget _highlights(BuildContext context) {
    final w = context.words, notes = _notes;
    if (notes == null) {
      return _trouble == null ? const SizedBox.shrink() : _again(_load);
    }
    if (notes.isEmpty) {
      return ContentsEmpty(
        Icons.highlight_outlined,
        w.notesHighlightsEmptyTitle,
        w.readerContentsHighlightsHint,
      );
    }
    return ListenableBuilder(
      listenable: r.numbered,
      builder: (context, _) => _list(ContentsTab.highlights, notes.length, (i) {
        final note = notes[i];
        final section = note.anchoredHere ? _section(note.href) : -1;
        final body = withoutTags(notePiece(note.body));
        return PlaceRow(
          (
            id: note.id,
            quote: note.quote.trim(),
            note: body.isEmpty ? null : body,
            chapter: _chapterAt(section, note.start),
            page: _page(section, note.start),
            marked: true,
            open: section < 0 ? null : () => _go(section, note.start),
            write: widget.acts.write == null
                ? null
                : () => unawaited(_write(note)),
            remove: () => _removeNote(context, note),
          ),
          _opened,
          _ground(context),
          key: ValueKey(note.id),
        );
      }),
    );
  }
}
