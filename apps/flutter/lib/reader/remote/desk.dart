import 'dart:async';

import 'package:flutter/foundation.dart';

import '../../data/api.dart';
import '../../data/catalog.dart';
import '../../data/reading_settings.dart';
import '../../data/remote.dart';
import '../held_book.dart';
import '../library_session.dart';
import '../tv_link.dart' show wayNamed, wayWord;
import 'card.dart';

class RemoteDesk extends ChangeNotifier {
  RemoteDesk(this.session, this.id, {this.page = true}) {
    session.tvs.lookClosely(_news);
    _shown = session.tvs.named(id);
    _page(on: true);
  }

  void _page({required bool on}) {
    if (!page) return;
    final offer = session.tvOffer;
    scheduleMicrotask(() => offer.pageOpened(on: on));
  }

  static const patience = Duration(milliseconds: 1500);
  static const _comes = Duration(seconds: 5);
  static const _guessLasts = Duration(milliseconds: 1800);

  final LibrarySession session;
  final bool page;
  String id;
  late final _remote = RemoteControl(session.api);
  RemoteNow? _shown;
  final _guess = <String, Object?>{};
  Timer? _guessing;
  Future<void> _queue = Future.value();
  String? _typed;
  bool _typing = false, _closed = false, leaving = false, _met = false;
  ApiFailure? _trouble;

  RemoteNow? get now {
    final shown = _shown;
    if (shown == null || _guess.isEmpty) return shown;
    return RemoteNow({...shown.data, ..._guess});
  }

  bool get known => _met || _shown != null || session.tvs.all.isNotEmpty;
  bool get reachable => session.tvs.failure == null;

  ApiFailure? takeTrouble() {
    final trouble = _trouble;
    _trouble = null;
    return trouble;
  }

  void _news() {
    if (_closed) return;
    final next = session.tvs.named(id);
    final sameField = next?.field?.id == _shown?.field?.id;
    if (!sameField) _typed = null;
    _met |= _shown != null || next != null;
    _shown = next;
    _guess.removeWhere((key, value) => next?.data[key] == value);
    if (_cardThere == _cardWanted) _cardWanted = null;
    notifyListeners();
  }

  void turnTo(String other) {
    if (id == other) return;
    id = other;
    _carded = null;
    _cardWanted = null;
    _guess.clear();
    _typed = null;
    _news();
  }

  void _expect(Json next) {
    _guess.addAll(next);
    _guessing?.cancel();
    _guessing = Timer(_guessLasts, () {
      _guess.clear();
      if (!_closed) notifyListeners();
    });
    notifyListeners();
  }

  Future<void> send(
    String action, {
    Json expect = const {},
    VoidCallback? refused,
  }) {
    if (expect.isNotEmpty) _expect(expect);
    final to = id;
    return _queue = _queue.then((_) async {
      if (_closed) return;
      try {
        await _remote.command(to, action);
      } on ApiFailure catch (e) {
        if (_closed || e.signedOut) return;
        _guess.clear();
        _trouble = e;
        refused?.call();
        notifyListeners();
      }
    });
  }

  bool occupied = false, _answers = false;
  bool get answers => _answers;
  set answers(bool on) {
    if (_answers == on || _closed) return;
    _answers = on;
    notifyListeners();
  }

  bool _private = false;
  bool get private => _private;
  bool get shows => now?.can('show') ?? false;
  bool get presses => now?.can('key') ?? false;

  void keepPrivate({required bool on}) {
    if (_private == on) return;
    _private = on;
    notifyListeners();
  }

  void last(String action) => unawaited(
    _remote.command(id, action).then<void>((_) {}, onError: (Object _) {}),
  );

  ReadingWay? get way => wayNamed(now?.mode);

  bool _hushed = false;

  void hush() {
    if (_hushed || !(now?.playing ?? false)) return;
    _hushed = true;
    unawaited(send('pause', expect: {'playing': false}));
  }

  void goOn() {
    if (!_hushed) return;
    _hushed = false;
    if (now?.playing ?? true) return;
    unawaited(send('play', expect: {'playing': true}));
  }

  void playPause() {
    _hushed = false;
    final playing = now?.playing ?? false;
    unawaited(send(playing ? 'pause' : 'play', expect: {'playing': !playing}));
  }

  void choose(ReadingWay next) =>
      unawaited(send('mode:${wayWord(next)}', expect: {'mode': wayWord(next)}));

  void bookmark() {
    final on = !(now?.bookmarked ?? false);
    unawaited(
      send('bookmark:${on ? 'on' : 'off'}', expect: {'bookmarked': on}),
    );
  }

  void pace(int next) =>
      unawaited(send('speed:$next', expect: {'speed': next}));

  String? _carded;
  bool? _cardWanted;
  Timer? _cardWait;

  bool get _cardThere => now?.can('uncard') ?? false;

  bool carded(String title) => _carded == title && (_cardWanted ?? _cardThere);

  void card(TvCard card) {
    _carded = card.title;
    _wantCard('card:${card.write()}', there: true);
  }

  void uncard() => _wantCard('uncard', there: false);

  void _wantCard(String action, {required bool there}) {
    _cardWanted = there;
    _cardWait?.cancel();
    _cardWait = Timer(_comes, _cardAsItIs);
    notifyListeners();
    unawaited(send(action, refused: _cardAsItIs));
  }

  void _cardAsItIs() {
    _cardWait?.cancel();
    if (_closed || _cardWanted == null) return;
    _cardWanted = null;
    notifyListeners();
  }

  void goTo(String href, int offset) => unawaited(send('place:$offset:$href'));

  void type(String text) {
    _typed = text;
    if (!_typing) unawaited(_type());
  }

  Future<void> _type() async {
    _typing = true;
    try {
      while (!_closed) {
        final text = _typed, field = _shown?.field;
        if (text == null || field == null) return;
        _typed = null;
        await send('text:${field.id}:$text');
      }
    } finally {
      _typing = false;
    }
  }

  Future<void> submit() async {
    while (_typing && !_closed) {
      await _queue;
    }
    final field = _shown?.field;
    if (field != null) await send('submit:${field.id}');
  }

  Future<void Function()?> bringHere({ReadingWay? way}) async {
    final shown = _shown;
    if (leaving || shown == null || !shown.reading) return null;
    leaving = true;
    notifyListeners();
    RemoteNow? kept;
    if (shown.can('settle')) {
      final settled = session.tvs.settled(id, within: patience);
      unawaited(send('settle', expect: const {'playing': false}));
      kept = await settled;
    } else if (shown.playing) {
      unawaited(send('pause'));
    }
    leaving = false;
    if (_closed) return null;
    notifyListeners();
    final at = kept ?? _shown ?? shown;
    final book = at.reading ? at.book : shown.book;
    final here = at.href != null ? at : shown;
    final place = kept != null || here.href == null
        ? null
        : '${here.href}#${here.offset ?? 0}';
    final move = HeldMove.of(way ?? wayNamed(here.mode));
    return () => session.readFrom?.call(book, place: place, way: move);
  }

  Future<RemoteFilmNow?> leaveFilm() async {
    final shown = _shown, film = shown?.film;
    if (leaving || shown == null || film == null) return null;
    leaving = true;
    notifyListeners();
    final settled = session.tvs.settled(id, within: patience);
    unawaited(send('settle', expect: const {'playing': false}));
    final kept = await settled;
    leaving = false;
    if (_closed) return null;
    notifyListeners();
    return kept?.film ?? _shown?.film ?? film;
  }

  @override
  void dispose() {
    _closed = true;
    _guessing?.cancel();
    _cardWait?.cancel();
    session.tvs.lookAway(_news);
    _page(on: false);
    super.dispose();
  }
}

Future<ReadingWay> chosenWay(LibrarySession session, CatalogBook book) async {
  final settings = await ReadingSettings.open(
    book.id,
    reader: session.reader.id,
  );
  return settings.way;
}

Future<void> readOnTv(
  LibrarySession session,
  RemoteNow tv,
  CatalogBook book,
) async {
  final played = await session.keepDocked?.call(book.id) ?? false;
  final way = tv.can('open')
      ? await _wayFor(session, tv, book, played: played)
      : null;
  await RemoteControl(
    session.api,
  ).command(tv.id, ['open', book.id, ?way].join(':'));
}

Future<String?> _wayFor(
  LibrarySession session,
  RemoteNow tv,
  CatalogBook book, {
  required bool played,
}) async {
  final waits = tv.can('goes-on'), listen = wayWord(ReadingWay.listen);
  if (played) return waits ? '$listen:on' : listen;
  final way = wayWord(await chosenWay(session, book));
  return way == listen && !waits ? null : way;
}
