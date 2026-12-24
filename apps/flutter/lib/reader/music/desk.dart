import 'dart:async';

import 'package:flutter/foundation.dart';

import '../../data/api.dart' show ApiFailure;
import '../../data/edition.dart';
import '../../data/music_shelf.dart';
import '../../domain/music.dart';
import '../../speech/music_output.dart';
import '../../speech/native_music.dart'
    if (dart.library.js_interop) '../../speech/web_music.dart';
import 'phone_player.dart';
import 'player.dart';

class MusicDesk extends ChangeNotifier {
  MusicDesk(this.shelf, {this.allowed = true, MusicOutput Function()? output})
    : makeOutput = output ?? makeMusicOutput;
  final MusicShelf shelf;
  final bool allowed;
  MusicOutput Function() makeOutput;

  static const _fresh = Duration(minutes: 2);
  List<MusicSource> sources = const [];
  final quieted = <String>{};
  final _books = <String, BookChoices>{};
  final _places = <String, MusicPlaces>{};
  late final preview = MusicPreview(this);
  Future<void>? _asking;
  DateTime? _asked;
  bool _closed = false;

  bool get offered => sources.isNotEmpty;
  MusicSource? source(String? id) =>
      sources.where((source) => source.id == id).firstOrNull;

  Future<void> ready() {
    final asked = _asked;
    if (asked != null && DateTime.now().difference(asked) < _fresh) {
      return Future.value();
    }
    return refresh();
  }

  Future<void> refresh() =>
      _asking ??= _refresh().whenComplete(() => _asking = null);

  Future<void> _refresh() async {
    if (!allowed || _closed) return;
    try {
      final found = await shelf.sources();
      if (_closed) return;
      _asked = DateTime.now();
      sources = found;
      notifyListeners();
    } on ApiFailure catch (_) {}
  }

  BookChoices choices(String book) => _books[book] ??= BookChoices(shelf, book);
  MusicPlaces places(MusicSource source) =>
      _places[source.id] ??= MusicPlaces(shelf, source);

  Future<bool> elsewhere(MusicSource source) async {
    if (!source.can.destinations) {
      return playsElsewhere(source.can, placed: false);
    }
    final places = this.places(source);
    if (places.known == null) await places.load();
    return playsElsewhere(source.can, placed: places.chosen);
  }

  @override
  void dispose() {
    _closed = true;
    preview.dispose();
    for (final book in _books.values) {
      book.dispose();
    }
    for (final place in _places.values) {
      place.dispose();
    }
    super.dispose();
  }
}

typedef MusicChapter = ({String href, String? title});

class BookChoices extends ChangeNotifier {
  BookChoices(this.shelf, this.book);
  final MusicShelf shelf;
  final String book;
  BookMusic? music;
  String? edition;
  List<MusicChapter> chapters = const [];
  int pressed = 0;
  bool _closed = false;
  Future<void>? _loading;

  void reading(String edition, List<MusicChapter> chapters) {
    if (this.edition != edition) music = null;
    this.edition = edition;
    this.chapters = chapters;
  }

  Future<void> load() =>
      _loading ??= _load().whenComplete(() => _loading = null);

  Future<void> _load() async => _took(await shelf.book(book, edition));

  Future<void> findChapters(
    Future<List<MusicChapter>> Function(Edition edition) name,
  ) async {
    if (edition != null) return;
    final found = await Editions(shelf.api).prepare(book, opening: false);
    final named = await name(found);
    if (_closed || edition != null) return;
    edition = found.id;
    chapters = named;
    await load();
  }

  void _took(BookMusic next) {
    if (_closed) return;
    music = next;
    notifyListeners();
  }

  Future<void> use(MusicSource source, MusicItem item) async {
    final next = await shelf.change(
      book,
      BookMusicChange(
        on: true,
        set: BookMusicSet.music,
        source: source.id,
        item: item.id,
        edition: edition,
      ),
    );
    pressed++;
    _took(next);
  }

  Future<void> turn({required bool on}) async {
    final before = music;
    if (before != null) {
      if (on) pressed++;
      _took(BookMusic(on: on, book: before.book, chapters: before.chapters));
    }
    try {
      _took(
        await shelf.change(book, BookMusicChange(on: on, edition: edition)),
      );
    } on ApiFailure {
      if (before != null) _took(before);
      rethrow;
    }
  }

  Future<void> give(
    Set<String> hrefs,
    BookMusicSet set, {
    MusicSource? source,
    MusicItem? item,
  }) async {
    final next = await shelf.change(
      book,
      BookMusicChange(
        on:
            set == BookMusicSet.music &&
                music?.on != true &&
                !plays(music?.book)
            ? true
            : null,
        set: set,
        source: source?.id,
        item: item?.id,
        edition: edition,
        chapters: hrefs.toList(),
      ),
    );
    if (next.on && music?.on != true) pressed++;
    _took(next);
  }

  @override
  void dispose() {
    _closed = true;
    super.dispose();
  }
}

class MusicPlaces extends ChangeNotifier {
  MusicPlaces(this.shelf, this.source);
  final MusicShelf shelf;
  final MusicSource source;
  MusicDestinations? known;
  bool _closed = false;

  MusicDestination? get place =>
      known?.destinations.where((place) => place.chosen).firstOrNull;
  String? get name => place?.name_ ?? known?.lost;
  bool get chosen => name != null;

  void _took(MusicDestinations next) {
    if (_closed) return;
    known = next;
    notifyListeners();
  }

  Future<void> load() async => _took(await shelf.places(source.id));
  Future<void> choose(String id) async =>
      _took(await shelf.choose(source.id, id));
  Future<void> leave() async => _took(await shelf.leave(source.id));

  @override
  void dispose() {
    _closed = true;
    super.dispose();
  }
}

class MusicPreview extends ChangeNotifier {
  MusicPreview(this.desk);
  final MusicDesk desk;
  PhonePlayer? _player;
  bool _closed = false;

  bool get on => _player != null;
  String? get track => _player?.track?.id;
  MusicTrouble? trouble;

  void hear(MusicSource source, MusicItem item, {int start = 0}) {
    trouble = null;
    var player = _player;
    if (player == null || player.source.id != source.id) {
      player?.dispose();
      player = _player = PhonePlayer(desk.shelf, source, desk.makeOutput())
        ..addListener(_changed)
        ..outside = (_) => stop();
    }
    unawaited(
      player.playFrom(
        MusicChoice(
          kind: MusicChoiceKind.fromJson(item.kind.wire),
          source: source.id,
          item: item.id,
          title: item.title,
          available: true,
        ),
        start: start,
      ),
    );
    if (!_closed) notifyListeners();
  }

  void _changed() {
    final failed = _player?.trouble;
    if (failed != null) {
      trouble = failed;
      stop();
    } else if (!_closed) {
      notifyListeners();
    }
  }

  void stop() {
    final player = _player;
    if (player == null) return;
    _player = null;
    player.removeListener(_changed);
    scheduleMicrotask(player.dispose);
    if (!_closed) notifyListeners();
  }

  @override
  void dispose() {
    _closed = true;
    _player?.dispose();
    _player = null;
    super.dispose();
  }
}
