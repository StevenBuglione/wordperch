import 'dart:async';

import 'package:flutter/widgets.dart';

import '../../data/films.dart';
import '../../data/watching.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import 'film_on_tv.dart';
import 'film_outside.dart';

class FilmRun with WidgetsBindingObserver {
  FilmRun(this.session, this.watching);
  final LibrarySession session;
  final Watching watching;
  late final _outside = FilmOutside(
    FilmOnTv(watching, resume: () => unawaited(watching.resume())),
    session.films,
    session.sounding,
  );
  final _done = Completer<void>();
  bool _away = false, _left = false, _closed = false, _follows = false;

  void start(
    VideoCard card, {
    bool trailer = false,
    bool beginning = false,
    Duration? from,
  }) {
    WidgetsBinding.instance.addObserver(this);
    session.sounding
      ..hush()
      ..addListener(_yield);
    watching.addListener(_goesOn);
    unawaited(
      watching.start(card, trailer: trailer, beginning: beginning, at: from),
    );
  }

  void speak(ReaderStrings words) => _outside.speak(words);

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    switch (state) {
      case AppLifecycleState.resumed:
        _away = false;
      case AppLifecycleState.hidden || AppLifecycleState.paused:
        if (_away) return;
        _away = true;
        unawaited(watching.pause());
      case AppLifecycleState.inactive || AppLifecycleState.detached:
        return;
    }
  }

  void _goesOn() => _follows |= watching.over && watching.next != null;

  void _yield() {
    if (session.sounding.on) unawaited(watching.pause());
  }

  bool leave() {
    if (!_left) _leave();
    return !watching.trailer &&
        session.lastFilm.card?.work == watching.card?.work;
  }

  void _leave() {
    _left = true;
    unawaited(watching.pause());
    final card = watching.card, length = watching.length;
    if (card == null || watching.trailer || !watching.ran) return;
    session.lastFilm.left(
      card,
      watching.over ? length ?? watching.at : watching.at,
      length,
      watching.next,
      follows: _follows,
      settled: _done.future,
    );
  }

  void close() {
    if (_closed) return;
    leave();
    _closed = true;
    _outside.dispose();
    session.sounding.removeListener(_yield);
    watching.removeListener(_goesOn);
    WidgetsBinding.instance.removeObserver(this);
    unawaited(watching.finish().whenComplete(_done.complete));
  }
}
