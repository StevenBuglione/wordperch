import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/foundation.dart';

import '../domain/last_opened.dart';
import 'films.dart';
import 'offline/storage.dart';

class LastFilm extends ChangeNotifier {
  LastFilm(this.films, {this.store, this.owner = ''}) {
    films.addListener(_heard);
    unawaited(_recall());
  }
  final Films films;
  final QueueStore? store;
  final String owner;
  static const _key = 'films.aside';

  int? _book, _opened, _aside;
  bool _known = false, _over = false, _closed = false;
  ({VideoCard? card})? _left;
  int _leaves = 0, _settling = 0;

  VideoCard? get card {
    if (_left case final left?) return left.card;
    if (!_known || _over) return null;
    final last = filmIsLast(
      film: films.watchedAt,
      book: math.max(_book ?? 0, _opened ?? 0),
      aside: _aside,
    );
    return last ? films.going.firstOrNull : null;
  }

  static int? recall(String? kept, String owner) => switch (kept?.split('\n')) {
    [final who, final at] when who == owner => int.tryParse(at),
    _ => null,
  };

  Future<void> _recall() async {
    try {
      await store?.access([_key], (bucket) {
        _aside ??= recall(bucket[_key], owner);
      });
    } on Object catch (_) {
      return;
    }
    notifyListeners();
  }

  void _heard() {
    if (_settling == 0) {
      _left = null;
      if (_over) _setAside();
      _over = false;
    }
    notifyListeners();
  }

  void _setAside() {
    final at = films.watchedAt;
    if (at == null || at == _aside) return;
    _aside = at;
    unawaited(_keep('$owner\n$at'));
  }

  Future<void> _keep(String aside) async {
    try {
      await store?.access([_key], (bucket) => bucket[_key] = aside);
    } on Object catch (_) {
      return;
    }
  }

  void bookReadAt(int? at) {
    if (_known && at == _book) return;
    _known = true;
    _book = at;
    notifyListeners();
  }

  void bookOpened() {
    _opened = DateTime.now().millisecondsSinceEpoch ~/ 1000;
    showBook();
  }

  void showBook() {
    _left = null;
    _over = _settling > 0;
    _setAside();
    notifyListeners();
  }

  void left(
    VideoCard card,
    Duration at,
    Duration? length,
    VideoCard? next, {
    required bool follows,
    required Future<void> settled,
  }) {
    final shown = switch (filmStop(at.inMilliseconds, length?.inMilliseconds)) {
      FilmStop.finished => (card: next),
      FilmStop.midway => (card: card.stopped(at, length)),
      FilmStop.early => follows ? (card: card) : null,
    };
    if (shown != null) {
      _over = false;
      _left = shown;
      notifyListeners();
    }
    unawaited(_settle(settled));
  }

  Future<void> _settle(Future<void> settled) async {
    final turn = ++_leaves, before = films.looks;
    _settling++;
    await settled;
    _settling--;
    if (_closed || turn != _leaves || films.looks == before) return;
    _heard();
  }

  @override
  void notifyListeners() {
    if (!_closed) super.notifyListeners();
  }

  @override
  void dispose() {
    _closed = true;
    films.removeListener(_heard);
    super.dispose();
  }
}

extension on VideoCard {
  VideoCard stopped(Duration at, Duration? length) => VideoCard(
    work: work,
    kind: kind,
    title: title,
    year: year,
    durationMs: durationMs,
    pictures: pictures,
    within: within,
    place: VideoPlace(
      positionMs: at.inMilliseconds,
      durationMs: length?.inMilliseconds,
      going: true,
      watched: place?.watched ?? false,
      changedAt: DateTime.now().millisecondsSinceEpoch ~/ 1000,
    ),
  );
}
