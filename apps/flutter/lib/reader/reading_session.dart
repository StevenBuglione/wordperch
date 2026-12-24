import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../data/api.dart';
import '../data/catalog.dart';
import '../data/edition.dart';
import '../data/notes.dart';
import '../data/offline/downloads.dart';
import '../data/offline/saved_copy.dart';
import '../data/print_pages.dart';
import '../data/progress.dart';
import '../data/reader_fonts.dart';
import '../data/reader_lookup.dart';
import '../data/reading_journal.dart';
import '../data/reading_settings.dart';
import '../domain/catch_up.dart';
import '../domain/focus_line.dart';
import '../domain/focus_turn.dart';
import '../domain/note_facts.dart';
import '../domain/print_layout.dart';
import '../domain/reader_citation.dart';
import '../domain/reading_pace.dart';
import '../domain/study_forms.dart';
import '../domain/text_anchor.dart';
import '../ui/reader_preferences.dart';
import 'book_pages.dart';
import 'chapter_letters.dart';
import 'chapter_style.dart';
import 'focus/playback.dart';
import 'focus/turn_stage.dart';
import 'music/reading_music.dart';
import 'open_over.dart';
import 'page_layout.dart';
import 'pages_beside.dart';
import 'ready_chapter.dart';

class ReadingSession extends ChangeNotifier {
  ReadingSession._(this.editions, this.edition, this.journal, this.look) {
    _refreshLook();
    addListener(_follow);
  }
  factory ReadingSession.still(Api api, String reader, ReadyChapter chapter) {
    final edition = chapter.edition;
    final r = ReadingSession._(
      Editions(api),
      edition,
      ReadingJournal(Progress(api, edition.id, reader), null),
      chapter.look,
    );
    r._book = chapter.bookId;
    r.section = edition.chapters.indexOf(chapter.href);
    r.offset = chapter.offset;
    r.text = chapter.source;
    r.sections = chapter.sections;
    r.pageFamily = chapter.family;
    r.pages = chapter.pages;
    r.markup = chapter.markup;
    r.focus = chapter.look.way == ReadingWay.focus;
    r.playback.mobilePace = true;
    if (r.focus) r.playback.layout(FocusLine(r.text), r.offset);
    return r;
  }

  ReaderLookup lookup(String book) =>
      ReaderLookup(editions, edition, journal.progress, book);
  List<Json> sections = [], contents = [];
  final completed = <String>{};
  final _completing = <String>{};
  int? chapter(String at) =>
      sections.where((s) => s['href'] == at).firstOrNull?['chapter'] as int?;
  Future<void> complete(String mode, {bool automatic = false}) async {
    final at = href;
    if (_closed ||
        editions.saved != null ||
        chapter(at) == null ||
        completed.contains(at) ||
        !_completing.add(at)) {
      return;
    }
    try {
      for (var attempt = 0; attempt < 10; attempt++) {
        if (await journal.flush(at)) break;
        if (_closed || journal.conflicted) return;
        await Future<void>.delayed(const Duration(milliseconds: 1500));
      }
      if (_closed || journal.conflicted) return;
      final result = await journal.progress.complete(
        at,
        editions.api.isDisplay ? 'tv' : mode,
      );
      if (_closed) return;
      completed.addAll(result);
      notifyListeners();
    } on ApiFailure {
      if (!automatic) rethrow;
    } finally {
      _completing.remove(at);
    }
  }

  ChapterTime get remaining => look.pace.remaining(sections, href, offset);
  Future<Json?>? _details;
  Future<List<Json>?>? _marks;
  Future<void>? caching;
  Future<Json?> _readTimes() async {
    try {
      final copy = editions.saved;
      final details = copy == null
          ? await Catalog(editions.api).details(_book)
          : copy.data['detail'] as Json?;
      if (_closed || details == null) return details;
      sections = (details['sections'] as List? ?? []).cast<Json>();
      contents = (details['contents'] as List? ?? []).cast<Json>();
      completed.addAll(
        sections
            .where((e) => e['completed'] == true)
            .map((e) => e['href'] as String),
      );
      notifyListeners();
      return details;
    } on ApiFailure catch (_) {
      return null;
    }
  }

  void _keep(Checkpoint place) {
    final current = book;
    final storage = downloads;
    if (editions.saved != null ||
        current == null ||
        storage == null ||
        original ||
        href != place.href) {
      return;
    }
    caching = storage.keepCurrent(
      current,
      edition,
      place,
      source: text,
      details: _details,
      markup: _marks,
      placed: journal.saved != null,
    );
  }

  KeptSpot? _kept;
  bool get lookingBack => _kept?.held ?? false;
  BookSpot get place => switch (_kept) {
    final spot? when spot.held => spot.kept,
    _ => (chapter: section, offset: offset),
  };
  int? stopIn(String href) => switch (_kept) {
    final spot? when spot.held && edition.chapters[spot.kept.chapter] == href =>
      spot.kept.offset,
    _ => null,
  };
  double? get placeFraction {
    final at = place;
    return _fractionAt(edition.chapters[at.chapter], at.offset);
  }

  void _follow() {
    final spot = _kept;
    if (_further case final there? when !_beyond(there)) _further = null;
    if (spot == null || _closed) return;
    final now = spot.turnedTo((chapter: section, offset: offset));
    _kept = now.held ? now : null;
  }

  void lookBack() {
    final stopped = offset;
    final first = text.indexOf('\n\n');
    final start = breakBefore(
      text,
      stopped,
      heading: first > 0 && first < 120 ? first + 2 : 0,
    );
    if (start >= stopped || !validOffsets(text, start, start)) return;
    _kept = KeptSpot.lookingBack(
      kept: (chapter: section, offset: stopped),
      from: (chapter: section, offset: start),
    );
    seek(start);
  }

  int get _readBefore {
    var before = offset;
    for (final chapter in edition.chapters.take(section)) {
      before += edition.lengthOf(chapter) ?? 0;
    }
    return before;
  }

  int? _focusReturn;
  bool get returningToWord => _focusReturn == offset && !focus;
  ReadRange? _visiblePage;
  ReadRange? get visiblePage =>
      focus ? wordAt(text, offset)?.sentence : _visiblePage;
  set visiblePage(ReadRange? value) => _visiblePage = value;
  ValueChanged<bool>? turnPage, setNarration;
  bool Function()? narrating;
  Future<void> Function(CatalogBook)? openAnother;
  ChapterStyle? markup;
  late final String _book;
  late final Annotations notes;
  List<Json> _decorations = [];
  Json? _citation;
  ReadRange? get citedRange => switch (_citation) {
    {'start': final int start, 'end': final int end} => (
      start: start,
      end: end,
    ),
    _ => null,
  };
  bool markCitation(ReaderCitation quote) {
    final span = quote.match(_book, href, offset, text);
    if (_closed || span == null || imageOnly) return false;
    _citation = {'kind': 'highlight', 'start': span.start, 'end': span.end};
    markup = ChapterStyle(text, [..._decorations, ?_citation], href: href);
    notifyListeners();
    return true;
  }

  StudyForms noteForms = StudyForms.defaults;
  List<String> noteTopics = const [];
  Future<void> refreshMarks() async {
    final anchor = href, generation = _load;

    List<Annotation> entries = [];
    var forms = StudyForms.defaults;
    try {
      entries = await notes.all(_book, onForms: (value) => forms = value);
    } on ApiFailure catch (e) {
      if (e.signedOut) return;
    }
    if (_closed || generation != _load || anchor != href || imageOnly) return;
    noteForms = forms;
    _annotations = entries;
    noteTopics = {for (final note in entries) ...noteTags(note.body)}.toList();
    _entries = entries;
    _mark();
  }

  List<Annotation> _entries = const [];
  final _aside = <String>{};

  void setAside(Annotation note, {required bool aside}) {
    final changed = aside ? _aside.add(note.id) : _aside.remove(note.id);
    if (changed && !_closed && !imageOnly) _mark();
  }

  void _mark() {
    markup = ChapterStyle(
      text,
      [..._decorations, ?_citation],
      annotations: [
        for (final note in _entries)
          if (!_aside.contains(note.id)) note,
      ],
      href: href,
    );
    notifyListeners();
  }

  final ReadingSettings look;
  ReaderFonts? fonts;
  String? pageFamily;
  PageLayoutCache pages = PageLayoutCache();
  int _fontEpoch = 0;
  void connectFonts(ReaderFonts value) {
    fonts = value;
    unawaited(_loadFont());
  }

  Future<void> _loadFont() async {
    final turn = ++_fontEpoch;
    pageFamily = null;
    try {
      final loaded = await fonts?.load(look.font);
      if (!_closed && turn == _fontEpoch && loaded != null) {
        pageFamily = loaded;
        notifyListeners();
      }
    } on Object catch (_) {}
  }

  late final images = PrintPages(
    editions.api,
    edition.id,
    saved: editions.saved,
  );
  Downloads? downloads;
  CatalogBook? book;
  PrintLayout? print;
  bool get original => print != null && (!print!.hasText || look.original);
  bool get imageOnly => print != null && !print!.hasText;
  void appearance(void Function(ReadingSettings) apply) {
    pause();
    focus = false;
    apply(look);
    notifyListeners();
  }

  Future<void> showPrinted(bool value) async {
    if (value && print == null) {
      final result = await images.layout();
      if (!result.hasText ||
          result.pages.any((p) => !edition.chapters.contains(p.href))) {
        throw const ApiFailure(409, 'edition_changed');
      }
      print = result;
    }
    if (!value) {
      if (imageOnly) return;
      final current = section, at = offset;
      final source = await editions.chapter(edition, href);
      if (_closed || section != current || offset != at) return;
      if (!validOffsets(source, at, at)) {
        throw const ApiFailure(409, 'invalid_anchor');
      }
      _setText(source, at);
    }
    if (!_closed) appearance((v) => v.setOriginal(value));
  }

  void printedPosition(int index) {
    final page = print!.pages[index];
    final chapter = edition.chapters.indexOf(page.href);
    if (chapter < 0 || _closed) return;
    section = chapter;
    offset = page.offset;
    changed = true;
    notifyListeners();
  }

  final Editions editions;
  final Edition edition;
  final ReadingJournal journal;
  final prefs = ReaderPreferences();
  int section = 0, offset = 0;
  int get wpm => playback.speed;
  bool listening = false;
  final speaking = ValueNotifier(false);
  ReadingMusic? music;
  VoidCallback? stopVoice;
  final openOver = OpenOver();
  void spoken(int offset) {
    if (_closed || !validOffsets(text, offset, offset)) return;
    this.offset = offset;
    changed = true;
  }

  void listen() {
    pause();
    _focusReturn = null;
    focus = false;
    listening = true;
    look.chooseWay(ReadingWay.listen);
    notifyListeners();
  }

  bool focus = false, changed = false, _closed = false;
  String text = '';
  String get href => edition.chapters[section];
  Timer? _pulse;
  final turns = TurnStage();
  final holding = ValueNotifier(false);
  final stretch = FocusStretch();
  VoidCallback? onFocusBoundary, onFocusEnd, cancelSeek;
  late final playback = FocusPlayback(
    look,
    changed: notifyListeners,
    done: () {
      if (section + 1 < edition.chapters.length) {
        onFocusBoundary?.call();
      } else {
        unawaited(complete('focus', automatic: true));
        onFocusEnd?.call();
      }
    },
    progress: (start, end) {
      unawaited(journal.observe(href, text, start, end));
      offset = end;
      changed = true;
    },
  );
  String get word => playback.word;
  bool get playing => playback.playing;
  double? get bookFraction => _fractionAt(href, offset);

  double? _fractionAt(String at, int offset) {
    var before = 0, total = 0;
    for (final chapter in edition.chapters) {
      if (chapter == at) before = total;
      final length = edition.lengthOf(chapter);
      if (length == null) return null;
      total += length;
    }
    return total == 0 ? null : ((before + offset) / total).clamp(0.0, 1.0);
  }

  double get fraction => text.isEmpty
      ? 0
      : (focus && offset < text.length ? playback.position : offset) /
            text.length;

  static Future<ReadingSession> open(
    Api api,
    String reader,
    String id,
    String? target, {
    Annotations? annotations,
    Downloads? downloads,
    CatalogBook? book,
    bool offline = false,
    ReadyChapter? ready,
  }) async {
    Future<ReadingSession> read(SavedCopy? saved) => _open(
      api,
      reader,
      id,
      target,
      annotations,
      saved,
      downloads,
      book,
      ready,
    );
    if (!offline) {
      try {
        return await read(null);
      } on ApiFailure catch (e) {
        if (!e.unavailable || api.isDisplay || downloads == null) rethrow;
        final copy = await downloads.cached(id);
        if (copy == null) rethrow;
        return read(copy);
      }
    }
    final copy = await downloads?.cached(id);
    if (copy == null || api.isDisplay) throw const ApiFailure(0, 'not_saved');
    return read(copy);
  }

  static Future<ReadingSession> _open(
    Api api,
    String reader,
    String id,
    String? target,
    Annotations? annotations,
    SavedCopy? saved,
    Downloads? downloads,
    CatalogBook? book,
    ReadyChapter? ready,
  ) async {
    final editions = Editions(api, saved: saved);
    final edition = await editions.prepare(id);
    if (edition.chapters.isEmpty) throw const ApiFailure(422, 'no_text');
    final fixed = edition.layout == 'comic' || edition.layout == 'pdf-scan';
    final print = fixed
        ? await PrintPages(api, edition.id, saved: saved).layout()
        : null;
    if (print != null &&
        print.pages.any((p) => !edition.chapters.contains(p.href))) {
      throw const ApiFailure(409, 'edition_changed');
    }
    final progress = Progress(api, edition.id, reader);
    final place = saved == null ? await progress.current() : saved.place;
    final r = ReadingSession._(
      editions,
      edition,
      ReadingJournal(progress, place),
      await ReadingSettings.open(
        id,
        reader: reader,
        series: print?.comic == true ? print!.comicKey(id) : null,
      ),
    );
    r._book = id;
    r.downloads = downloads;
    r.book = book;
    if (book != null) r._details = r._readTimes();
    r.notes = annotations ?? Annotations(api, reader);
    r.print = print;
    try {
      if (edition.layout == 'pdf' && r.look.original) {
        try {
          r.print = await r.images.layout();
        } on ApiFailure catch (e) {
          if (e.signedOut) rethrow;
        }
      }
      var anchor = target ?? place?.href ?? edition.chapters.first;
      var offset = target == null ? place?.offset ?? 0 : 0;
      if (target != null && !edition.chapters.contains(target)) {
        final split = target.lastIndexOf('#');
        if (split > 0) {
          anchor = target.substring(0, split);
          offset = int.tryParse(target.substring(split + 1)) ?? -1;
          if (offset < 0) throw const ApiFailure(409, 'invalid_anchor');
        }
      }
      final section = edition.chapters.indexOf(anchor);
      if (section < 0) throw const ApiFailure(409, 'edition_changed');
      if (ready != null &&
          target == null &&
          !r.original &&
          ready.matches(id, edition, anchor) &&
          validOffsets(ready.source, offset, offset)) {
        r.section = section;
        r._setText(ready.source, offset);
        r.markup = ready.markup;
        r.pages = PageLayoutCache(ready.pages.current);
        if (r.sections.isEmpty) r.sections = ready.sections;
      } else {
        await r.load(section, offset);
      }
      if (target == null &&
          !r.original &&
          book != null &&
          _returns(book, place, r._readBefore)) {
        r.lookBack();
      }
      r.changed = false;
      if (target == null && !r.original) {
        r.focus = r.look.way == ReadingWay.focus;
        r.listening = r.look.way == ReadingWay.listen;
        r._keep(
          place ??
              (
                href: r.href,
                offset: r.offset,
                revision: 0,
                device: null,
                at: null,
              ),
        );
      }
      r._pulse = Timer.periodic(
        const Duration(seconds: 2),
        (_) => r.journal.step(),
      );
      return r;
    } on Object catch (_) {
      r.dispose();
      rethrow;
    }
  }

  static const _lettersAMinute = 1000;

  static bool _returns(CatalogBook book, Checkpoint? place, int before) {
    final at = place?.at;
    if (at == null || book.loan != null) return false;
    final saved = DateTime.fromMillisecondsSinceEpoch(at * 1000);
    return ReturnToBook(
          away: DateTime.now().difference(saved),
          read: Duration(minutes: before ~/ _lettersAMinute),
          opening: book.percent >= 100 || book.status == 'finished'
              ? BookOpening.finished
              : BookOpening.resumed,
        ).size !=
        CatchUpSize.nothing;
  }

  BookPages? _numbered;
  BookPages get numbered => _numbered ??= BookPages(this);
  PagesBeside? _beside;
  PagesBeside get beside => _beside ??= PagesBeside(numbered);
  final _near = <int, Future<(String, ChapterStyle?)>>{};
  Future<(String, ChapterStyle?)> peek(int chapter) {
    final kept = _near.remove(chapter) ?? _peek(chapter);
    _near[chapter] = kept;
    if (_near.length > 3) {
      final oldest = _near.keys.first;
      _near.removeWhere((key, _) => key == oldest);
    }
    unawaited(_forgetFailed(chapter, kept));
    return kept;
  }

  Future<void> _forgetFailed(
    int chapter,
    Future<(String, ChapterStyle?)> kept,
  ) async {
    try {
      await kept;
    } on Object {
      if (_near[chapter] == kept) _near.removeWhere((key, _) => key == chapter);
    }
  }

  Future<(String, ChapterStyle?)> _peek(int chapter) async {
    final anchor = edition.chapters[chapter], current = book;
    final local = current == null || editions.saved != null
        ? null
        : await downloads?.localText(current, edition, anchor);
    final source = local ?? await editions.chapter(edition, anchor);
    List<Json> marks;
    try {
      marks = await editions.markup(edition.id, anchor);
    } on ApiFailure catch (e) {
      if (!e.unavailable) return (source, null);
      final copy = await downloads?.cached(_book, edition: edition.id);
      marks = copy?.marks(anchor) ?? [];
    }
    return (
      source,
      ChapterStyle(source, marks, annotations: _annotations, href: anchor),
    );
  }

  int _load = 0;
  List<Annotation> _annotations = const [];
  Future<void> load(int chapter, int at, {PageLayout? ready}) async {
    pause();
    if (chapter < 0 || chapter >= edition.chapters.length) return;
    if (imageOnly) {
      final page = print!.pageOf(edition.chapters[chapter], 0);
      if (page < 0) throw const ApiFailure(409, 'edition_changed');
      printedPosition(page);
      return;
    }
    final generation = ++_load;
    final anchor = edition.chapters[chapter];
    final current = book;
    final marking = ready == null ? _fetchMarks(anchor) : null;
    final String source;
    if (ready != null) {
      source = ready.source;
    } else {
      final local = current == null || editions.saved != null
          ? null
          : await downloads?.localText(current, edition, anchor);
      if (_closed || generation != _load) return;
      source = local ?? await editions.chapter(edition, anchor);
      if (_closed || generation != _load) return;
    }
    if (at < 0) at = source.length;
    if (!validOffsets(source, at, at)) {
      throw const ApiFailure(409, 'invalid_anchor');
    }
    final marks = marking == null ? null : await letters.styled(marking);
    if (_closed || generation != _load) return;
    section = chapter;
    _setText(source, at, ready: ready, marking: marking, marks: marks);
  }

  void _setText(
    String source,
    int at, {
    PageLayout? ready,
    Future<List<Json>?>? marking,
    List<Json>? marks,
  }) {
    pages = PageLayoutCache(ready);
    text = source;
    markup =
        ready?.markup ??
        (marks == null
            ? null
            : ChapterStyle(
                source,
                marks,
                annotations: _annotations,
                href: href,
              ));
    letters.show(leans: markup?.leaning ?? false);
    _decorations = marks ?? [];
    _citation = null;
    _marks = _loadStyle(_load, href, marking);
    playback.layout(FocusLine(text), at);
    seek(at);
  }

  Future<List<Json>?> _fetchMarks(String anchor) async {
    try {
      return await editions.markup(edition.id, anchor);
    } on ApiFailure catch (e) {
      if (e.signedOut) return null;
      if (!e.unavailable) return const [];
      final copy = await downloads?.cached(_book, edition: edition.id);
      return copy?.marks(anchor) ?? const [];
    }
  }

  Future<List<Json>?> _loadStyle(
    int generation,
    String anchor,
    Future<List<Json>?>? marking,
  ) async {
    bool current() => !_closed && generation == _load && anchor == href;
    final marks = await (marking ?? _fetchMarks(anchor));
    if (marks == null || !current()) return marks;
    if (markup == null) await letters.before(marks);
    if (!current()) return marks;
    letters.show(leans: marks.any(ChapterStyle.leans));
    _decorations = marks;
    unawaited(refreshMarks());
    return marks;
  }

  late final letters = ChapterLetters(
    family: () => pageFamily != null
        ? null
        : look.serif
        ? 'Newsreader'
        : 'Inter',
    changed: () {
      if (!_closed) notifyListeners();
    },
  );

  void seek(int at) {
    pause();
    if (!validOffsets(text, at, at)) return;
    _focusReturn = null;
    offset = at;
    playback.select(at);
    changed = true;
    notifyListeners();
  }

  void paceStep(int index) {
    final speeds = look.speeds;
    final next = speeds[index.clamp(0, speeds.length - 1)];
    if (next != wpm) pace(next);
  }

  void pace(int next, {bool keepClock = false}) {
    final limit = playback.mobilePace ? look.phoneTop : look.top;
    look.set('focusWpm', next.clamp(150, limit).toString());
    if (!keepClock || playback.voiced) playback.restart();
    notifyListeners();
  }

  void _refreshLook() {
    prefs.font = ((look.scale - 1) * 10).round().clamp(-2, 5);
  }

  void adjust(String key, String value) {
    look.set(
      key,
      key == 'font' ? fonts?.catalog?.stamp(value) ?? value : value,
    );
    if (key == 'font') unawaited(_loadFont());
    _refreshLook();
    notifyListeners();
  }

  void restyle(void Function(ReadingSettings look) edit) {
    final before = look.font;
    edit(look);
    if (look.font != before) unawaited(_loadFont());
    _refreshLook();
    notifyListeners();
  }

  void defaults({bool promote = false}) {
    look.reset(promote: promote);
    unawaited(_loadFont());
    _refreshLook();
    notifyListeners();
  }

  void mode(bool next) {
    turns.clear();
    pause();
    stopVoice?.call();
    listening = false;
    playback.select(offset);
    _focusReturn = focus && !next ? offset : null;
    focus = next;
    look.chooseWay(next ? ReadingWay.focus : ReadingWay.page);
    notifyListeners();
  }

  void sentence(int sign) {
    final target = playback.sentence(sign);
    if (target == null) return;
    final resume = playing;
    seek(target);
    if (resume) toggle();
  }

  void pause() {
    if (!playing) return;
    playback.stop();
    notifyListeners();
  }

  void toggle() {
    if (turns.go case final go?) {
      go();
      return;
    }
    stretch.touched();
    if (playing) {
      pause();
      return;
    }
    if (!focus || text.isEmpty) return;
    if (offset == text.length) seek(0);
    playback.play();
    notifyListeners();
  }

  void start() {
    if (playing || !focus || text.isEmpty) return;
    playback.play();
    notifyListeners();
  }

  static const _apart = 400;

  bool ahead(Checkpoint checkpoint) {
    final there = edition.chapters.indexOf(checkpoint.href);
    return there > section ||
        there == section && checkpoint.offset > offset + _apart;
  }

  Future<bool> save() async {
    _follow();
    if (!changed || lookingBack) return true;
    final place = (href: href, offset: offset);
    final storage = downloads;
    bool ok;
    try {
      ok = await journal.save(place);
      if (!ok &&
          editions.api.isDisplay &&
          journal.remote != null &&
          !ahead(journal.remote!)) {
        journal.acceptRevision();
        ok = await journal.save(place);
      }
    } on ApiFailure catch (e) {
      if (storage == null || !e.unavailable) rethrow;
      final local = (
        href: place.href,
        offset: place.offset,
        revision: journal.revision,
        device: null,
        at: null,
      );
      if (!await storage.books.place(_book, edition.id, local, waiting: true)) {
        rethrow;
      }
      if (place == (href: href, offset: offset)) changed = false;
      return true;
    }
    if (ok && storage != null && journal.saved != null) {
      final checkpoint = journal.saved!;
      try {
        await storage.books.place(
          _book,
          edition.id,
          checkpoint,
          waiting: false,
        );
        _keep(checkpoint);
      } on Object catch (_) {}
    }
    if (ok && place == (href: href, offset: offset)) changed = false;
    return ok;
  }

  Checkpoint? _further;
  Checkpoint? get further => _further;

  bool _beyond(Checkpoint checkpoint) {
    final at = place, there = edition.chapters.indexOf(checkpoint.href);
    return there > at.chapter ||
        there == at.chapter && checkpoint.offset > at.offset + _apart;
  }

  Future<void> lookElsewhere() async {
    if (editions.saved != null || editions.api.isDisplay) return;
    try {
      final found = await journal.elsewhere();
      if (_closed) return;
      _further = found != null && _beyond(found) ? found : null;
      notifyListeners();
    } on ApiFailure catch (_) {}
  }

  Future<void> goFurther() async {
    final there = _further;
    if (there == null) return;
    _further = null;
    _kept = null;
    journal.take(there);
    await useRemote();
  }

  Future<void> useRemote() async {
    final place = journal.remote;
    final chapter = place == null ? 0 : edition.chapters.indexOf(place.href);
    if (chapter < 0) throw const ApiFailure(409, 'edition_changed');
    await load(chapter, place?.offset ?? 0);
    journal.acceptRevision();
    changed = false;
  }

  @override
  void dispose() {
    _closed = true;
    letters.dispose();
    _beside?.dispose();
    _numbered?.dispose();
    music?.dispose();
    speaking.dispose();
    _pulse?.cancel();
    onFocusBoundary = null;
    onFocusEnd = null;
    turns.dispose();
    playback.stop();
    prefs.dispose();
    unawaited(journal.close());
    super.dispose();
  }
}
