import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';

import '../data/access.dart';
import '../data/adding/open.dart';
import '../data/adding/queue.dart';
import '../data/adding/server.dart';
import '../data/alerts/alerts.dart';
import '../data/answer_saves.dart';
import '../data/api.dart';
import '../data/arrival.dart';
import '../data/audiobooks.dart';
import '../data/book_trailers.dart';
import '../data/browse.dart';
import '../data/catalog.dart';
import '../data/catch_ups.dart';
import '../data/conversations.dart';
import '../data/cover_line.dart';
import '../data/cover_size.dart';
import '../data/discovery.dart';
import '../data/films.dart';
import '../data/helpers.dart';
import '../data/home_rest.dart';
import '../data/kept_answers.dart';
import '../data/last_film.dart';
import '../data/music_shelf.dart';
import '../data/note_drafts.dart';
import '../data/notebook.dart';
import '../data/notebook/page_desk.dart';
import '../data/notebook/page_store.dart';
import '../data/notebook/server_pages.dart';
import '../data/notes.dart';
import '../data/offline/cards.dart';
import '../data/offline/downloads.dart';
import '../data/offline/font_cache.dart';
import '../data/offline/kept_covers.dart';
import '../data/offline/notes.dart';
import '../data/offline/platform_store.dart';
import '../data/offline/replay.dart';
import '../data/offline/saved_books.dart';
import '../data/offline/sound_carrier.dart';
import '../data/offline/sound_files.dart';
import '../data/offline/storage.dart';
import '../data/offline/watched_store.dart';
import '../data/quiet_questions.dart';
import '../data/reader_account.dart';
import '../data/reader_fonts.dart';
import '../data/reading_settings.dart';
import '../data/remote.dart';
import '../data/shelf_repository.dart';
import '../data/system_shelf.dart';
import '../data/task_feed.dart';
import '../data/test_rounds.dart';
import '../data/tv_covers.dart';
import '../data/unsent_words.dart';
import '../data/waiting_places.dart';
import 'alert_words.dart';
import 'changes_elsewhere.dart';
import 'focus/profile.dart';
import 'held_book.dart';
import 'held_covers.dart';
import 'listening/heard_book.dart';
import 'listening_dock.dart';
import 'music/desk.dart';
import 'reading_spot.dart';
import 'ready_chapter.dart';
import 'remote/offer.dart';
import 'sounding.dart';
import 'tv_controls.dart';
import 'tv_link.dart';
import 'tv_watch.dart';
import 'watch/film_on_tv.dart';
import 'watch/film_run.dart';
import 'watch/film_seat.dart';

class LibrarySession extends ChangeNotifier {
  LibrarySession(this.access, this._reader, {this.offline = false});
  final bool offline;
  Downloads? downloads;
  TvLink? tv;
  late final waiting = api.isDisplay ? WaitingPlaces(api, reader.id) : null;
  final _onTv = ValueNotifier<TvControls?>(null);
  ValueListenable<TvControls?> get onTv => _onTv;
  void showOnTv(TvControls controls) => _onTv.value = controls;
  void leaveTv(TvControls controls) {
    if (!_disposed && _onTv.value == controls) _onTv.value = null;
  }

  final _filmOnTv = ValueNotifier<FilmOnTv?>(null);
  ValueListenable<FilmOnTv?> get filmOnTv => _filmOnTv;
  void showFilmOnTv(FilmOnTv film) => _filmOnTv.value = film;
  void leaveFilmOnTv(FilmOnTv film) {
    if (!_disposed && _filmOnTv.value == film) _filmOnTv.value = null;
  }

  Future<bool> finish(String book, {required bool over}) async {
    final left = downloads?.finishes;
    if (!offline) {
      try {
        await browse.change(book, 'finished', over);
        return true;
      } on ApiFailure catch (failure) {
        if (left == null || !failure.unavailable) rethrow;
      }
    }
    if (left == null) throw const ApiFailure(0, 'not_saved');
    await left.keep(book, over: over);
    return false;
  }

  void Function()? cancelReconnect, _cancelRefusals;
  double _screenPixels() =>
      PlatformDispatcher.instance.views.firstOrNull?.physicalSize.width ?? 0;

  Future<void> _connect(QueueStore store) async {
    if (api.isDisplay) {
      await rememberOwner(store, null);
      return;
    }
    if (offline || _disposed) return;
    try {
      await downloads!.keeper?.kept.connect();
    } on Object catch (_) {}
    try {
      await downloads!.books.connect();
      if (!_disposed) unawaited(downloads?.reached());
      if (!_disposed) downloads?.watchPictures(_screenPixels);
    } on Object catch (_) {}
  }

  void resumePending(void Function(QueueNotice) tell) {
    final store = platformStore();
    if (store == null) return;
    var held = false;
    void notice(QueueNotice said) {
      if (said.trouble == QueueTrouble.libraryNeeded ||
          said.trouble == QueueTrouble.serverRefuses) {
        if (held) return;
        held = true;
      }
      tell(said);
    }

    _cancelRefusals = whenRefused(
      WatchedStore.onThisDevice,
      () => notice((trouble: QueueTrouble.nothingKept, count: 1)),
    );
    final owner = ownerKey(api.server, reader.id, display: api.isDisplay);
    if (!api.isDisplay) {
      downloads =
          Downloads(
              SavedBooks(store, platformFiles(), owner),
              api,
              reader.id,
              allowed: !offline && reader.permissions['download'] != false,
              sounds: deviceSounds(),
              carrier: deviceCarrier(),
            )
            ..held = (refusal) {
              if (heldNotice(refusal) case final trouble?) {
                notice((trouble: trouble, count: 1));
              }
            };
      if (!offline) {
        cancelReconnect = store.listen((key) {
          if (key.isEmpty) unawaited(downloads!.reached());
        });
      }
    }
    unawaited(_connect(store));
    if (!api.isDisplay) {
      notes.drafts = NoteDrafts(store, owner);
      unsentWords = UnsentWords(store, owner);
      notes.queue =
          NoteQueue(
              store,
              owner,
              () async => (await Accounts(api).me()).id == reader.id,
              notes.submit,
            )
            ..notice = notice
            ..start();
    }
    notebook.reviews = CardQueue(store, owner, notebook.grade)
      ..notice = notice
      ..start();
    if (!offline && !api.isDisplay) unawaited(pages.resume());
  }

  TaskFeed? _feed;
  TaskFeed? get activity {
    if (_disposed || offline || !reader.canAsk) return null;
    return _feed ??=
        TaskFeed(
            Conversations(api, reader.id),
            memory: api.isDisplay ? null : const SeenActivity(),
            changed: elsewhere.heard,
          )
          ..addListener(_attend)
          ..start();
  }

  final _attention = ValueNotifier(0);
  ValueListenable<int> get attention {
    final _ = activity;
    return _attention;
  }

  void _attend() {
    if (_disposed) return;
    _attention.value = account.unread.value + (_feed?.activity.attention ?? 0);
  }

  final Access access;
  ReaderIdentity _reader;
  ReaderIdentity get reader => _reader;

  Future<void> refreshReader() async {
    try {
      final found = await access.restore();
      if (_disposed || found == null || found.id != _reader.id) return;
      _reader = found;
      notifyListeners();
    } on Object catch (_) {}
  }

  Api get api => access.api;
  FocusProfile? _focusProfile;
  FocusProfile get focusProfile => _focusProfile ??= FocusProfile(fonts);
  late final fonts = _fonts();
  ReaderFonts _fonts() {
    final store = platformStore();
    return ReaderFonts(
      api,
      reader.id,
      cache: store == null || api.isDisplay
          ? null
          : FontCache(reader.id, store, platformFiles()),
    );
  }

  late final music = MusicDesk(MusicShelf(api), allowed: !offline);
  late final trailers = HomeTrailers(api);
  late final films = Films(api, offline: offline);
  late final lastFilm = LastFilm(
    films,
    store: api.isDisplay ? null : platformStore(),
    owner: ownerKey(api.server, reader.id, display: api.isDisplay),
  );
  final filmSeats = FilmSeats();
  final filmRun = ValueNotifier<FilmRun?>(null);
  Future<void> closeFilm() async => filmRun.value?.close();
  final sounding = Sounding();
  late final account = ReaderAccount(api)..unread.addListener(_attend);
  late final alerts = DeviceAlerts(account, reader.id, wording: reminderWords);
  late final shelves = ShelfRepository(api);
  late final browse = Browse(api);
  late final catalog = Catalog(api);
  late final helpers = HelperDesk(api, changed: () => unawaited(lookAgain()));
  late final notebook = Notebook(notes);
  PageDesk? _pageDesk;
  PageDesk get pages => _pageDesk ??= PageDesk(
    ServerPages(api, reader.id),
    PageStore(
      api.isDisplay ? null : platformStore(),
      ownerKey(api.server, reader.id, display: api.isDisplay),
    ),
    events: activity?.conversation,
  );
  late final answerSaves = AnswerSaves(notes);
  late final keptAnswers = KeptAnswers(notes);
  late final notes = Annotations(api, reader.id);
  late CatchUps? catchUps = offline ? null : ServerCatchUps(api, reader.id);
  UnsentWords? unsentWords;
  late TestRounds? testRounds = offline
      ? null
      : ServerTestRounds(api, reader.id);
  late QuietQuestions? quietQuestions = offline || api.isDisplay
      ? null
      : ServerQuietQuestions(api, reader.id);
  late final _coverLine = CoverLine<Uint8List?>();
  late final _tvCovers = TvCovers(
    catalog,
    keptCovers(ownerKey(api.server, reader.id, display: true)),
  );
  static const _coversOnTv = 40 << 20;
  late final homeRest = HomeRest(api, offline: offline);

  Future<bool> keepsProjects() async {
    if (_projects || startProject == null) return _projects;
    try {
      await Conversations(api, reader.id).projects();
      return _projects = true;
    } on Object catch (_) {
      return false;
    }
  }

  final readingSpot = ValueNotifier<ReadingSpot?>(null);
  final resumeShown = ValueNotifier<String?>(null);
  bool hasOpenedBook = false, phoneResume = false;
  void Function(CatalogBook book)? readBook, showBook;
  void Function(BuildContext context, String id)? openNote;
  void Function(CatalogBook book, {ReadingWay? way})? readAgain;
  void Function(CatalogBook book, ReadingWay way)? readNext;
  ValueChanged<String>? searchFor;
  bool Function()? endFind;
  void Function(CatalogBook book, {String? place, HeldMove? way})? readFrom;
  ValueChanged<String>? putDown;
  void Function(RemoteNow tv)? takeHanded;
  bool Function(HeardBook book)? playRecording;
  void Function(ListeningItem item)? openListening;
  bool Function(HeardBook ended, HeardBook next)? followRecording;
  final heard = ValueNotifier<HeardBook?>(null);
  ValueChanged<CatalogBook>? catchUpOn;
  void Function(String name, List<CatalogBook> books)? startProject;
  bool _projects = false;
  Future<bool> Function(String book)? keepDocked;
  VoidCallback? backAtBook;
  late final tvs = TvWatch(api, offline: offline)
    ..known = (() => elsewhere.marks.known)
    ..changed = elsewhere.heard;
  late final tvOffer = TvOffer(tvs);
  final _pages =
      <Object, ({String book, String href, int offset}) Function()>{};
  void openPage(
    Object page,
    ({String book, String href, int offset}) Function() place,
  ) => _pages[page] = place;
  void closePage(Object page) {
    final open = _pages.remove(page);
    if (open != null && _pages.isEmpty) elsewhere.stoppedReading();
  }

  ({String href, int offset})? pageOf(String book) {
    for (final place in _pages.values.toList().reversed) {
      final now = place();
      if (now.book == book) return (href: now.href, offset: now.offset);
    }
    return null;
  }

  void rememberReading(ReadingSpot? spot) {
    if (_disposed) return;
    hasOpenedBook = true;
    readingSpot.value = spot;
    if (spot == null) return;
    _gone.remove(spot.book.id);
    unawaited(_adding?.opened(spot.book.id));
  }

  final _gone = <String>{};
  void tellGone(String book, {required bool gone}) {
    if (_disposed) return;
    if (!gone) {
      _gone.remove(book);
      return;
    }
    _gone.add(book);
    putDown?.call(book);
    if (readingSpot.value?.book.id != book) return;
    hasOpenedBook = false;
    readingSpot.value = null;
    if (_home case final home?) unawaited(_show(home));
  }

  CatalogBook? _next(Discovery home) => [
    ?home.askBook,
    ...home.reading,
  ].where((book) => !_gone.contains(book.id)).firstOrNull;

  Future<void> _shelve(Discovery home) async {
    if (!SystemShelf.supported || api.isDisplay) return;
    final shelf = <String, CatalogBook>{
      if (home.canRead)
        for (final book in [?home.featured, ...home.reading.take(11)])
          book.id: book,
    };
    final books = await Future.wait([
      for (final book in shelf.values)
        cover(book.id, CoverSize.full).then<ShelvedBook>(
          (art) => (
            id: book.id,
            title: book.title,
            author: book.author,
            cover: art?.bytes,
          ),
        ),
    ]);
    if (!_disposed) await const SystemShelf().show(books);
  }

  Future<Discovery>? _home;
  List<String> _readingOrder = const [];
  List<String> get readingOrder => _readingOrder;
  Discovery? _filled;
  Arrival? _arriving;
  Arrival? get arriving => _arriving;
  String? _language;
  bool _asking = false;
  bool get asking => _asking;

  Future<Discovery> get home {
    if (_home case final existing?) return existing;
    _asking = true;
    return _show(
      _whole(
        Discovery.load(api, language: _language).onError<ApiFailure>((_, _) {
          _arriving = Arrival.slow;
          return _filled!;
        }, test: (e) => e.unavailable && _filled != null),
        again: true,
      ),
    );
  }

  static const _patience = Duration(seconds: 1);

  Future<Discovery> _whole(Future<Discovery> page, {bool again = false}) async {
    final rest = Future.wait([
      for (final asked in [films.look(again: again), homeRest.look()])
        asked.then((_) {}, onError: (_) {}),
    ]);
    final found = await page;
    await rest.timeout(_patience, onTimeout: () => const []);
    return found;
  }

  void speak(String language, int wpm) {
    helpers.speak(language, wpm);
    homeRest.pace(wpm);
    if (api.language != language) {
      api.language = language;
      unawaited(alerts.languageChanged());
    }
    final before = _language;
    _language = language;
    if (before != null && before != language && _home != null) {
      unawaited(lookAgain());
    }
  }

  Future<bool> _unsent(ReadingSpot? spot) async {
    final book = spot?.book.id;
    if (book == null) return false;
    try {
      return await waiting?.of(book) != null ||
          await downloads?.waits(book) == true;
    } on Object catch (_) {
      return true;
    }
  }

  late final elsewhere = ChangesElsewhere(
    _returned,
    reading: () => _pages.isNotEmpty,
    onTv: api.isDisplay,
  );
  bool _quietly = false;
  bool get quietly => _quietly;

  Future<void> _returned() async {
    if (_disposed || offline) return;
    unawaited(downloads?.carryOn());
    helpers.changedElsewhere();
    if (_home == null) return;
    if (_pages.isEmpty && !await _unsent(readingSpot.value)) {
      hasOpenedBook = false;
    }
    await lookAgain();
  }

  bool _holds(CatalogBook book) => switch (readingSpot.value) {
    final spot? =>
      spot.book.id == book.id &&
          spot.chapter == book.chapter &&
          spot.percent == book.percent,
    null => false,
  };

  Future<void> lookAgain() async {
    final before = _home;
    final Discovery found;
    try {
      found = await _whole(Discovery.load(api, language: _language));
    } on Object catch (_) {
      return;
    }
    if (_disposed || _home != before) return;
    final still = found.arriving != null && found.arriving == _arriving;
    if (still && (found.offline || !found.hasBooks)) return;
    await _show(Future.value(found));
    if (_disposed) return;
    _quietly = true;
    notifyListeners();
    _quietly = false;
  }

  Future<Discovery> _show(Future<Discovery> loaded) {
    late final Future<Discovery> request;
    void settled() {
      if (request == _home) _asking = false;
    }

    Discovery kept(Discovery found) {
      final filled = _filled;
      if (found != filled) _arriving = found.arriving;
      final empty = !found.hasBooks && found.arriving != null;
      return empty && filled != null ? filled : found;
    }

    request = loaded.whenComplete(settled).then(kept).then((result) {
      if (request == _home && !_disposed) {
        if (result.hasBooks) _filled = result;
        lastFilm.bookReadAt(result.lastReadAt);
        unawaited(_shelve(result));
        if (result.helpers?.cards.isNotEmpty ?? false) {
          unawaited(helpers.keepTime());
        }
        _readingOrder = List.unmodifiable({
          ?result.featured?.id,
          for (final book in result.reading) book.id,
        });
        if (!result.canRead) {
          readingSpot.value = null;
        } else if (!hasOpenedBook) {
          final book = _next(result);
          if (book != null && _holds(book)) return result;
          if (book != null && !book.finished) {
            final settings = ReadingSettings.open(book.id, reader: reader.id);
            _ways.putIfAbsent(book.id, () => settings.then((s) => s.way));
            unawaited(
              settings.then((s) {
                if (_disposed || request != _home || hasOpenedBook) return;
                ReadingSpot spot([ReadyChapter? ready]) => ReadingSpot(
                  book,
                  s.way,
                  book.chapter,
                  book.percent,
                  wpm: s.way == ReadingWay.focus ? s.phoneSpeed : null,
                  chapterTitle: book.chapterTitle,
                  ready: ready,
                );
                final first = spot();
                readingSpot.value = first;
                if (downloads case final storage?
                    when phoneResume && !api.isDisplay) {
                  unawaited(
                    ReadyChapter.local(storage, book, s).then((ready) {
                      if (ready != null &&
                          !_disposed &&
                          request == _home &&
                          !hasOpenedBook &&
                          readingSpot.value == first) {
                        readingSpot.value = spot(ready);
                      }
                    }),
                  );
                }
              }),
            );
          } else {
            readingSpot.value = null;
          }
        }
      }
      return result;
    });
    return _home = request;
  }

  Future<bool> get admin => access.administers;
  AddingQueue? _adding;
  AddingQueue? get adding => _adding;

  void takeBooks(AddingQueue queue) {
    if (_disposed) return queue.dispose();
    _adding?.dispose();
    _adding = queue;
    unawaited(queue.start());
    notifyListeners();
  }

  void openAddedBooks() {
    if (_disposed || offline || api.isDisplay || _adding != null) return;
    takeBooks(
      openAdding(
        api,
        reader.id,
        ServerAdding(api, reader.id),
        arrived: refresh,
      ),
    );
  }

  bool _disposed = false;
  final _ways = <String, Future<ReadingWay>>{};
  ({String book, ReadingWay way})? _returning;

  void returningToShelf(String book, ReadingWay way) {
    _returning = (book: book, way: way);
    final _ = _ways.remove(book);
  }

  ReadingWay? returningWay(String book) =>
      _returning?.book == book ? _returning?.way : null;

  Future<ReadingWay> openingWay(String id) {
    if (_ways[id] case final existing?) return existing;
    late final Future<ReadingWay> request;
    request = ReadingSettings.open(id, reader: reader.id).then((s) {
      if (_ways[id] == request && _returning?.book == id) _returning = null;
      return s.way;
    });
    return _ways[id] = request;
  }

  late final _covers = HeldCovers(
    _fetchCover,
    sizes: !offline && !api.isDisplay,
    most: api.isDisplay ? 600 : 120,
    heaviest: api.isDisplay ? _coversOnTv : null,
  );
  ResizeImage? lastCover(String id) => _covers.last(id);
  bool coverless(String id) => _covers.none(id);

  AudiobookShelf get recordings =>
      downloads?.recordings ?? AudiobookShelf(api, reader.id);

  final _lent = <String, Future<Uint8List?> Function(CoverSize)>{};
  void lendCover(String id, Future<Uint8List?> Function(CoverSize) read) =>
      _lent[id] = read;

  void rememberCover(String id, ResizeImage image) {
    if (!_disposed) _covers.remember(id, image);
  }

  void showCover(String id, MemoryImage? image) {
    if (_disposed) return;
    _covers.replace(id, image);
    refresh();
  }

  Future<MemoryImage?> cover(String id, int pixels) =>
      _covers.cover(id, pixels);

  Future<SizedCover> _fetchCover(String id, CoverSize size) async {
    if (_lent[id] case final lent?) {
      return (bytes: await lent(size), size: size);
    }
    if (!offline && !api.isDisplay) return catalog.coverAt(id, size);
    final bytes = await (offline
        ? downloads?.cover(id) ?? Future<Uint8List?>.value()
        : _coverLine.ask(() => _tvCovers.cover(id)));
    return (bytes: bytes, size: CoverSize.whole);
  }

  void sendWaiting() {
    if (_disposed || offline) return;
    unawaited(downloads?.reached());
    unawaited(notes.queue?.wake());
    unawaited(notebook.reviews?.wake());
  }

  void refresh() {
    if (_disposed) return;
    elsewhere.marks.caughtUp();
    _ways.clear();
    _home = null;
    _readingOrder = const [];
    notifyListeners();
  }

  @override
  void dispose() {
    _disposed = true;
    elsewhere.close();
    _adding?.dispose();
    helpers.dispose();
    music.dispose();
    trailers.dispose();
    unawaited(closeFilm());
    filmRun.dispose();
    lastFilm.dispose();
    filmSeats.dispose();
    films.dispose();
    homeRest.dispose();
    sounding.dispose();
    _focusProfile?.dispose();
    readingSpot.dispose();
    heard.dispose();
    alerts.dispose();
    _pageDesk?.dispose();
    _feed?.dispose();
    _attention.dispose();
    cancelReconnect?.call();
    _cancelRefusals?.call();
    downloads?.dispose();
    tv?.dispose();
    tvs.dispose();
    _onTv.dispose();
    _filmOnTv.dispose();
    notebook.reviews?.dispose();
    notes.queue?.dispose();
    if (api.isDisplay) _tvCovers.close();
    _covers.clear();
    super.dispose();
  }
}
