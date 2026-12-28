import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../data/api.dart';
import '../data/book_privacy.dart';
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
import '../data/waiting_places.dart';
import '../domain/book_outline.dart' show firstWordsOf;
import '../domain/focus_line.dart';
import '../domain/focus_turn.dart';
import '../domain/note_facts.dart';
import '../domain/print_layout.dart';
import '../domain/printed_chapters.dart';
import '../domain/reader_citation.dart';
import '../domain/reading_pace.dart';
import '../domain/study_forms.dart';
import '../domain/text_anchor.dart';
import '../speech/online.dart';
import '../ui/reader_preferences.dart';
import 'book_pages.dart';
import 'chapter_letters.dart';
import 'chapter_style.dart';
import 'chapters_near.dart';
import 'focus/playback.dart';
import 'focus/turn_stage.dart';
import 'i18n/language.dart';
import 'music/desk.dart' show MusicChapter;
import 'music/reading_music.dart';
import 'music/scored_book.dart';
import 'open_over.dart';
import 'page_layout.dart';
import 'pages_beside.dart';
import 'reading_chapters.dart';
import 'reading_opening.dart';
import 'ready_chapter.dart';
import 'saved_reading.dart';
import 'steady_place.dart';
import 'stopped_place.dart';
import 'words_ahead.dart';

class ReadingSession extends ChangeNotifier with ScoredBook {
  ReadingSession(
    this.bookId,
    this.editions,
    this.edition,
    this.journal,
    this.look,
  ) {
    _refreshLook();
    addListener(stopped.follow);
  }
  @override
  bool showsItself = false;
  factory ReadingSession.still(Api api, String reader, ReadyChapter chapter) {
    final edition = chapter.edition;
    final r = ReadingSession(
      chapter.bookId,
      Editions(api),
      edition,
      ReadingJournal(Progress(api, edition.id, reader), null),
      chapter.look,
    );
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
  late final chapters = ReadingChapters(this, notifyListeners);
  List<Json> get sections => chapters.sections;
  set sections(List<Json> value) => chapters.sections = value;
  List<Json> get contents => chapters.contents;
  set contents(List<Json> value) => chapters.contents = value;
  Set<String> get completed => chapters.completed;
  int? chapter(String at) => chapters.number(at);
  int? asked([(int, int)? place]) => chapters.asked(place);
  int? get closing => asked((section, text.length));
  Future<void> complete(String mode, {bool automatic = false}) =>
      chapters.complete(mode, automatic: automatic);

  late final stopped = StoppedPlace(this);
  void refresh() => notifyListeners();

  PrintedChapters? get printed => chapters.printed;
  ChapterTime get remaining =>
      look.pace.remaining(sections, href, offset, printed);

  int? _focusReturn;
  bool get returningToWord => _focusReturn == offset && !focus;
  ReadRange? _visiblePage;
  ReadRange? get visiblePage =>
      focus ? wordAt(text, offset)?.sentence : _visiblePage;
  set visiblePage(ReadRange? value) => _visiblePage = value;
  ValueChanged<bool>? turnPage, setNarration;
  bool Function()? copySelected;
  bool Function()? narrating;
  Future<void> Function(CatalogBook)? openAnother;
  ChapterStyle? markup;
  final String bookId;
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
    final span = quote.match(bookId, href, offset, text);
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
      entries = await notes.all(bookId, onForms: (value) => forms = value);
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

  @override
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
      show(source, at);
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
  @override
  final speaking = ValueNotifier(false);
  @override
  ReadingMusic? music;
  @override
  String get musicEdition => edition.id;
  @override
  List<MusicChapter> get musicChapters => [
    for (final href in edition.chapters)
      (
        href: href,
        title: switch (sections.where((s) => s['href'] == href).firstOrNull) {
          final section =>
            section?['title'] as String? ??
                firstWordsOf(section, shownWords.language),
        },
      ),
  ];
  VoidCallback? stopVoice;
  final openOver = OpenOver();
  void spoken(int offset) {
    if (_closed || !validOffsets(text, offset, offset)) return;
    this.offset = offset;
    changed = true;
  }

  void listen() {
    turns.clear();
    pause();
    _focusReturn = null;
    focus = false;
    listening = true;
    look.chooseWay(ReadingWay.listen);
    notifyListeners();
    unawaited(toWords());
  }

  bool focus = false, changed = false, _closed = false;
  bool get closed => _closed;
  String text = '';
  @override
  String get href => edition.chapters[section];
  Timer? _pulse;
  SteadyPlace? _steady;
  void recordReading() {
    _pulse = Timer.periodic(const Duration(seconds: 2), (_) => journal.step());
    if (!editions.api.isDisplay) _steady = SteadyPlace(this);
  }

  final turns = TurnStage();
  final holding = ValueNotifier(false);
  final stretch = FocusStretch();
  VoidCallback? onFocusBoundary, onFocusEnd, cancelSeek;
  void Function(OnlineAnswer? answer)? onFocusSilent;
  Future<OnlineAnswer> mayReadOnline() => OnlineSpeech.voice(
    private: () async => (await BookPrivacy(
      editions.api,
      journal.progress.reader,
      bookId,
    ).read()).blocked,
  );

  late final playback = FocusPlayback(
    look,
    mayGoOnline: mayReadOnline,
    fellSilent: (answer) => onFocusSilent?.call(answer),
    changed: notifyListeners,
    done: () {
      if (offset < text.length || following != null) {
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
  double? get bookFraction => fractionAt(href, offset);
  double? fractionAt(String at, int offset) {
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
    WaitingPlaces? waiting,
  }) async {
    Future<ReadingSession> read(SavedCopy? saved) => openReading(
      api,
      reader,
      id,
      target,
      annotations: annotations,
      saved: saved,
      downloads: downloads,
      book: book,
      ready: ready,
      waiting: waiting,
    );
    if (!offline) {
      try {
        return await read(null);
      } on ApiFailure catch (e) {
        final waits = e.unavailable || e.libraryRejected;
        if (!waits || api.isDisplay || downloads == null) rethrow;
        final copy = await downloads.cached(id);
        if (copy == null) rethrow;
        return read(copy);
      }
    }
    final copy = await downloads?.cached(id);
    if (copy == null || api.isDisplay) throw const ApiFailure(0, 'not_saved');
    return read(copy);
  }

  BookPages? _numbered;
  BookPages get numbered => _numbered ??= BookPages(this);
  PagesBeside? _beside;
  PagesBeside get beside => _beside ??= PagesBeside(numbered);
  late final _near = ChaptersNear(this);
  Future<NearChapter> peek(int chapter) => _near.peek(chapter);

  int _load = 0;
  List<Annotation> _annotations = const [];
  List<Annotation> get annotations => _annotations;
  Future<void> load(int chapter, int at, {PageLayout? ready}) async {
    pause();
    if (chapter < 0 || chapter >= edition.chapters.length) return;
    if (ready == null) (chapter, at) = worded.landing(chapter, at);
    if (imageOnly) {
      final page = print!.pageOf(edition.chapters[chapter], 0);
      if (page < 0) throw const ApiFailure(409, 'edition_changed');
      printedPosition(page);
      return;
    }
    final generation = ++_load;
    final anchor = edition.chapters[chapter];
    final current = book;
    final marking = ready == null ? _near.marks(anchor) : null;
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
    show(source, at, ready: ready, marking: marking, marks: marks);
  }

  void show(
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
    saving.marks = _loadStyle(_load, href, marking);
    playback.layout(FocusLine(text), at);
    seek(at);
  }

  Future<List<Json>?> _loadStyle(
    int generation,
    String anchor,
    Future<List<Json>?>? marking,
  ) async {
    bool current() => !_closed && generation == _load && anchor == href;
    final marks = await (marking ?? _near.marks(anchor));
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
    if (next) unawaited(toWords());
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
    if (!focus) return;
    if (text.isEmpty) return unawaited(toWords().then((_) => start()));
    if (offset == text.length) seek(0);
    playback.play();
    notifyListeners();
  }

  void start() {
    if (playing || !focus || text.isEmpty) return;
    playback.play();
    notifyListeners();
  }

  bool ahead(Checkpoint checkpoint) {
    final there = edition.chapters.indexOf(checkpoint.href);
    return there > section ||
        there == section && checkpoint.offset > offset + StoppedPlace.apart;
  }

  bool near(Checkpoint checkpoint) =>
      checkpoint.href == href &&
      (checkpoint.offset - offset).abs() <= StoppedPlace.apart;

  WaitingPlaces? waiting;
  Future<bool> get unsent async => await waiting?.of(bookId) != null;
  late final saving = SavedReading(this);
  Future<bool> save() async {
    if (await saving.save()) return true;
    if (editions.api.isDisplay) return false;
    final there = journal.remote;
    if (there != null &&
        (journal.begun ||
            !journal.reading.begins &&
                (ahead(there) || stopped.startedAgain))) {
      await stopped.lookElsewhere();
      return false;
    }
    journal.acceptRevision();
    changed = true;
    return saving.save();
  }

  Future<void> useRemote() async {
    final place = journal.remote;
    final chapter = place == null ? 0 : edition.chapters.indexOf(place.href);
    if (chapter < 0) throw const ApiFailure(409, 'edition_changed');
    final begun = journal.begun;
    await load(chapter, place?.offset ?? 0);
    journal.acceptRevision();
    changed = false;
    if (begun) await saving.leave(place);
    await waiting?.sent(bookId);
  }

  @override
  void dispose() {
    _closed = true;
    letters.dispose();
    _beside?.dispose();
    _numbered?.dispose();
    music?.dispose();
    _steady?.dispose();
    speaking.dispose();
    _pulse?.cancel();
    onFocusBoundary = null;
    onFocusEnd = null;
    onFocusSilent = null;
    turns.dispose();
    playback.stop();
    prefs.dispose();
    unawaited(journal.close());
    super.dispose();
  }
}
