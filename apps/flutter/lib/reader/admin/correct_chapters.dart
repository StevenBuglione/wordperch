import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/admin_door.dart';
import '../../data/api/calls.g.dart';
import '../../data/api/models.g.dart';
import '../../data/audiobooks.dart';
import '../../domain/chapter_correction.dart';
import '../../domain/narration.dart';
import '../../domain/recording.dart';
import '../../ui/glass_menu.dart';
import '../../ui/leave_page.dart';
import '../chapter_name.dart' show recordedName;
import '../chats/ask_words.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../listening/heard_book.dart';
import '../listening/recorded_book.dart';
import '../reading_time.dart';
import '../server/settings_list.dart';
import '../settings/heading.dart';
import 'administering.dart';
import 'common.dart';

Future<bool> correctsChapters(LibrarySession session) async =>
    !session.api.isDisplay &&
    !session.offline &&
    (await session.access.standing()).manages;

Future<void> openChapterCorrections(
  BuildContext context,
  LibrarySession session,
  String recording,
) async {
  await openPreference<void>(context, CorrectChapters(session, recording));
}

class CorrectChapters extends StatefulWidget {
  const CorrectChapters(this.session, this.id, {super.key});
  final LibrarySession session;
  final String id;

  @override
  State<CorrectChapters> createState() => _CorrectChaptersState();
}

class _CorrectChaptersState extends State<CorrectChapters> {
  static const longest = 300;
  late final _calls = ApiCalls(widget.session.api);
  CorrectedChapters? _shown;
  AudiobookDetails? _book;
  Recording? _recording;
  Retold? _problemSaid;
  String? get _problem => _problemSaid?.call(shownWords);
  bool _busy = false, _changed = false;
  int? _chapter;

  RecordedBook? get _heard => switch (widget.session.heard.value) {
    final RecordedBook book when book.id == widget.id => book,
    _ => null,
  };
  RecordedBook? _watched;

  RecordedPlace? get _here => switch ((_heard, _book?.audiobook.place)) {
    (final heard?, _) => heard.here,
    (_, final saved?) => AudiobookJournal.at(saved),
    _ => null,
  };

  @override
  void initState() {
    super.initState();
    widget.session.heard.addListener(_watch);
    _watch();
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) unawaited(_load());
    });
  }

  void _watch() {
    _watched?.removeListener(_moved);
    _watched = _heard?..addListener(_moved);
    if (mounted) _moved();
  }

  void _moved() {
    final now = switch ((_recording, _here)) {
      (final recording?, final here?) => recording.chapterAt(here),
      _ => null,
    };
    if (now != _chapter) setState(() => _chapter = now);
  }

  @override
  void dispose() {
    widget.session.heard.removeListener(_watch);
    _watched?.removeListener(_moved);
    if (_changed) {
      final session = widget.session;
      unawaited(
        session.recordings
            .details(widget.id)
            .then((_) => session.refresh(), onError: (Object _) {}),
      );
    }
    super.dispose();
  }

  Future<void> _load() async {
    setState(() => _problemSaid = null);
    try {
      _book = await widget.session.recordings.details(widget.id);
    } on Object catch (failure) {
      if (mounted) setState(() => _problemSaid = (_) => humanError(failure));
      return;
    }
    if (!mounted) return;
    await _run(() => _calls.getCorrectedChapters(audiobook: widget.id));
    if (mounted && _shown == null && _problem == null) leavePage(context);
  }

  Future<void> _run(Future<CorrectedChapters> Function() work) async {
    if (_busy) return;
    setState(() => _busy = true);
    try {
      final done = await administering(
        context,
        AdminDoor(widget.session.api),
        context.words.libraryChaptersReason,
        work,
      );
      if (done.value case final now? when mounted) _take(now);
    } on ApiFailure catch (failure) {
      if (!mounted) return;
      if (failure.code == 'audiobook_changed') {
        toast(context, context.words.libraryChaptersChanged);
        _busy = false;
        return _load();
      }
      if (_shown == null) {
        _problemSaid = (_) => humanError(failure);
      } else {
        toast(context, humanError(failure));
      }
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  void _take(CorrectedChapters now) {
    final book = _book;
    if (book == null) return;
    _shown = now;
    _recording = Recording(
      [for (final part in book.parts) part.lengthMs],
      [
        for (final chapter in now.chapters)
          (
            title: chapter.title,
            part: chapter.part,
            start: chapter.startMs,
            end: chapter.endMs,
          ),
      ],
    );
    _moved();
  }

  Future<void> _correct(
    ChapterCorrectionKind kind, {
    int? chapter,
    String? title,
    int? startMs,
  }) => _run(() async {
    final shown = _shown!;
    final now = await _calls.correctChapter(
      audiobook: widget.id,
      body: ChapterCorrection(
        version: shown.version,
        revision: shown.revision,
        kind: kind,
        chapter: chapter,
        title: title,
        startMs: startMs,
      ),
    );
    _changed = true;
    unawaited(_heard?.renew());
    return now;
  });

  String _name(int index) => recordedName(
    context.words,
    _recording!.chapters[index].title,
    index,
    _recording!.chapters.length,
  );

  Future<void> _rename(int index) async {
    final words = context.words;
    final title = await askForWords(
      context,
      title: words.libraryChaptersName,
      words: _recording!.chapters[index].title ?? '',
      limit: longest,
      replaces: false,
    );
    final line = title?.replaceAll(RegExp(r'\s+'), ' ').trim();
    if (!mounted || line == null || line.isEmpty) return;
    if (line == _recording?.chapters.elementAtOrNull(index)?.title) return;
    await _correct(ChapterCorrectionKind.title, chapter: index, title: line);
  }

  Future<void> _choose(BuildContext row, int index) async {
    final words = context.words, recording = _recording!, here = _here;
    final chosen = await showGlassMenu<VoidCallback>(
      row,
      dismiss: words.commonClose,
      items: [
        GlassMenuItem(
          () => unawaited(_rename(index)),
          words.libraryChaptersRename,
          Icons.edit_outlined,
        ),
        if (here != null && chapterCanStart(recording, index, here))
          GlassMenuItem(
            () => unawaited(
              _correct(
                ChapterCorrectionKind.start,
                chapter: index,
                startMs: here.at,
              ),
            ),
            words.libraryChaptersStart,
            Icons.schedule,
          ),
        if (chapterCanGo(recording, index))
          GlassMenuItem(
            () => unawaited(
              _correct(ChapterCorrectionKind.remove, chapter: index),
            ),
            words.commonRemove,
            Icons.delete_outline,
            destructive: true,
          ),
      ],
    );
    if (mounted) chosen?.call();
  }

  String? _time() {
    final here = _here, chapter = _chapter;
    if (here == null || chapter == null) return null;
    final gone = Duration(
      milliseconds: here.at - _recording!.chapters[chapter].start,
    );
    if (gone.isNegative) return null;
    return context.words.libraryChaptersHere(
      _heard?.clock(gone) ?? spokenClock(gone, 1),
    );
  }

  Widget _row(int index) {
    final recording = _recording!, words = context.words;
    Widget line(String? detail) => Builder(
      builder: (row) => SettingsLine(
        _name(index),
        value: switch (recording.lengthOf(index)) {
          final length? => spelledTime(
            words,
            (length / Duration.millisecondsPerMinute).round().clamp(1, 99999),
          ),
          null => null,
        },
        detail: detail,
        menu: true,
        open: _busy ? null : () => unawaited(_choose(row, index)),
      ),
    );
    if (index != _chapter) return line(null);
    return ListenableBuilder(
      listenable: Listenable.merge([_watched]),
      builder: (_, _) => line(_time()),
    );
  }

  @override
  Widget build(BuildContext context) {
    final words = context.words, shown = _shown;
    return PhoneSettingsPage(
      words.libraryBookChapters,
      [
        if (_problem case final problem?)
          Notice(problem, retry: () => unawaited(_load()))
        else if (shown == null)
          const Padding(
            padding: EdgeInsets.only(top: 80),
            child: Center(child: CircularProgressIndicator()),
          )
        else
          SettingsGroup(
            [for (final (i, _) in shown.chapters.indexed) _row(i)],
            footer: words.libraryChaptersNote,
            indent: ListMeasure.start,
          ),
      ],
      actions: [
        if (shown != null && shown.revision > 0)
          GlassSurface(
            child: circle(
              words.readerUndo,
              Icons.undo,
              () => unawaited(_correct(ChapterCorrectionKind.undo)),
              flat: true,
            ),
          ),
      ],
    );
  }
}
