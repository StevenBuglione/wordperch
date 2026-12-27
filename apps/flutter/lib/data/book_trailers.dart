import 'dart:async';

import 'package:flutter/foundation.dart';

import 'api.dart';
import 'api/calls.g.dart';
import 'api/models.g.dart';
import 'film_screen.dart';

class HomeTrailers extends ChangeNotifier {
  HomeTrailers(this.api, {FilmScreen Function()? screen})
    : _make = screen ?? makeFilmScreen;
  final Api api;
  final FilmScreen Function() _make;
  late final FilmScreen screen = _make();

  static const _fresh = Duration(minutes: 5);
  static const settled = Duration(milliseconds: 500);
  Map<String, String> _works = const {};
  Stopwatch? _asked;
  Timer? _arriving;
  bool _asking = false, _closed = false, _chosen = true;
  bool _home = false, _through = false;

  bool get any => _works.isNotEmpty;
  String? workOf(String book) => _works[book];

  void choose({required bool on}) {
    if (on == _chosen) return;
    _chosen = on;
    unawaited(_match());
  }

  void homeShows({required bool on}) {
    if (_closed || !api.isDisplay) return;
    _arriving?.cancel();
    if (!on) {
      _home = false;
      unawaited(_match());
    } else if (!_home) {
      _arriving = Timer(settled, () {
        _home = true;
        unawaited(_match());
      });
    }
  }

  Future<void> _match() async {
    final through = _home && any && _chosen;
    if (through == _through) return;
    _through = through;
    await screen.seeThrough(on: through);
  }

  Future<void> look() async {
    final asked = _asked;
    if (!api.isDisplay || _asking) return;
    if (asked != null && asked.elapsed < _fresh) return;
    _asking = true;
    try {
      final found = await ApiCalls(api).displayTrailers();
      if (_closed) return;
      _asked = Stopwatch()..start();
      final works = {for (final one in found.books) one.book: one.work};
      final changed = !mapEquals(works, _works);
      _works = works;
      await _match();
      if (!_closed && changed) notifyListeners();
    } on ApiFailure catch (_) {
    } finally {
      _asking = false;
    }
  }

  Future<Uri> open(String work) async {
    final play = await ApiCalls(api).displayVideoPlay(
      work: work,
      body: const VideoPlayRequest(part: VideoPart.trailer),
    );
    return api.server.resolve(play.address);
  }

  @override
  void dispose() {
    _closed = true;
    _arriving?.cancel();
    if (_through) unawaited(screen.seeThrough(on: false));
    super.dispose();
  }
}
