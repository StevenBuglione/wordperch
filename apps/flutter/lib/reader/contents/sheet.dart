import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart' show Json;
import '../../data/bookmarks.dart';
import '../../data/notes.dart';
import '../../domain/study_entry.dart';
import '../../kit.dart';
import '../../ui/haptics.dart';
import '../../ui/reader_segments.dart';
import '../../ui/reader_sheet.dart';
import '../../ui/wp_glyph.dart';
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
});

Future<(int, int)?> showContents(
  BuildContext context,
  ReadingSession r,
  Places places, {
  required bool offline,
  required ContentsTab tab,
  required ContentsActs acts,
}) => showReaderSheet<(int, int)>(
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
    if (!scroll.hasClients || r.section == 0) return;
    final all = scroll.position;
    final share = r.section / r.edition.chapters.length;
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
    _undo.offer(
      context,
      context.words.readerHighlightDeleted,
      undo: () {
        if (mounted) _putBack(note);
      },
      finish: () async {
        try {
          await r.notes.remove(note);
          await r.refreshMarks();
        } on Object {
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
    if (section < 0) return context.words.clientEarlierEdition;
    final raw = _facts(section)?['title'];
    return raw is String && raw.trim().isNotEmpty
        ? raw.trim()
        : context.words.libraryChapter(section + 1);
  }

  String _words(String excerpt, int section) {
    final lines = excerpt.trim().split(RegExp(r'\s*\n\s*'));
    final titled =
        lines.length > 1 &&
        lines.first.toLowerCase() == _title(section).toLowerCase();
    return lines.skip(titled ? 1 : 0).join(' ');
  }

  String? _page(int section, int offset) =>
      section < 0 ? null : r.numbered.pageOf(section, offset)?.toString();

  String? _firstPage(int section) =>
      r.numbered.numbers?.firstOf(section).toString();

  int _depth(int section) => switch (_facts(section)?['depth']) {
    final int depth => depth.clamp(0, 3),
    _ => 0,
  };

  Json? _facts(int section) => r.sections
      .where((part) => part['href'] == r.edition.chapters[section])
      .firstOrNull;

  Color _ground(BuildContext context) =>
      ReadingPanel.groundOf(r, context, Tones.of(context));

  void _go(int section, int offset) =>
      Navigator.pop(context, (section, offset));

  @override
  Widget build(BuildContext context) {
    final height = MediaQuery.sizeOf(context).height;
    final natural = 150.0 + 49 * r.edition.chapters.length;
    return ReadingPanel(
      r,
      height: natural.clamp(height * .6, height * .84),
      child: Builder(
        builder: (context) => Column(
          children: [
            _heading(context),
            _tabs(context),
            Expanded(
              child: IndexedStack(
                index: tab.index,
                sizing: StackFit.expand,
                children: [
                  _chapters(context),
                  ListenableBuilder(
                    listenable: Listenable.merge([widget.places, r.numbered]),
                    builder: (context, _) => _bookmarks(context),
                  ),
                  _highlights(context),
                ],
              ),
            ),
          ],
        ),
      ),
    );
  }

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

  Widget _list(ContentsTab of, int count, Widget Function(int i) row) =>
      ListView.separated(
        controller: _scrolls[of],
        padding: const EdgeInsets.fromLTRB(10, 2, 10, 24),
        itemCount: count,
        separatorBuilder: (_, i) =>
            of == ContentsTab.contents &&
                (i == r.section ||
                    i + 1 == r.section ||
                    i + 1 == r.edition.chapters.length)
            ? const SizedBox(height: 1)
            : const ContentsLine(),
        itemBuilder: (_, i) => row(i),
      );

  Widget _chapters(BuildContext context) => ListenableBuilder(
    listenable: Listenable.merge([r, r.numbered]),
    builder: (context, _) {
      final chapters = r.edition.chapters;
      final extra = widget.offline ? 0 : 1;
      final counted = r.numbered.numbers != null;
      return _list(ContentsTab.contents, chapters.length + extra, (i) {
        if (i == chapters.length) return _plugins();
        final minutes = counted || r.listening
            ? null
            : r.look.pace.section(
                r.sections
                    .where((part) => part['href'] == chapters[i])
                    .firstOrNull,
              );
        return ChapterRow(
          _title(i),
          _firstPage(i) ??
              switch (minutes) {
                final time? => context.words.libraryMinutesShort(time),
                null => null,
              },
          () => _go(i, 0),
          current: i == r.section,
          depth: _depth(i),
          done: r.completed.contains(chapters[i]),
          key: i == r.section ? _here : null,
        );
      });
    },
  );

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
          quote: _words(mark.excerpt, section),
          note: null,
          chapter: _title(section),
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
            chapter: _title(section),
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
