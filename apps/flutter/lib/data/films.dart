import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter/painting.dart';

import 'api.dart';
import 'api/calls.g.dart';
import 'api/models.g.dart';
import 'cover_line.dart';
import 'watching.dart' show FilmPlayer;

export 'api/models.g.dart'
    show
        VideoBook,
        VideoCard,
        VideoFile,
        VideoKind,
        VideoLine,
        VideoMark,
        VideoPicture,
        VideoPictureKind,
        VideoPlace,
        VideoPlay,
        VideoSeason,
        VideoShelf,
        VideoSubtitleTrack,
        VideoWatched,
        VideoWithin,
        VideoWork;

enum FilmOrder { title, added }

enum Told { saved, forgotten, lost }

typedef FilmSubtitles = ({
  String id,
  Uri address,
  String? name,
  String? language,
  bool forced,
  bool sounds,
});

class Films extends ChangeNotifier {
  Films(this.api, {this.offline = false}) : _calls = ApiCalls(api) {
    _open[api] = this;
  }
  final Api api;
  final bool offline;
  final ApiCalls _calls;
  FilmPlayer Function()? player;

  static const _fresh = Duration(minutes: 2);
  static const _pauses = [3, 5, 8, 15, 30];
  static final _open = Expando<Films>();
  static const _patience = Duration(seconds: 1);
  static const _room = 24 << 20, _found = 50;
  static const widths = [240, 480, 960, 1920];

  bool _films = false, _series = false, _closed = false;
  List<VideoCard> _newest = const [], _going = const [];
  int? _watchedAt;
  int _looks = 0;
  Stopwatch? _asked;
  Future<void>? _asking;
  Timer? _next;
  final _line = CoverLine<MemoryImage?>(most: 4);
  final _kept = <String, Future<MemoryImage?>>{};
  final _weights = <String, int>{};
  final _drawings = <String, MemoryImage>{};

  bool get films => _films;
  bool get series => _series;
  bool get any => _films || _series;
  bool get known => _asked != null;
  List<VideoCard> get newest => _newest;
  List<VideoCard> get going => _going;
  int? get watchedAt => _watchedAt;
  int get looks => _looks;

  Future<VideoShelf> shelf({
    VideoKind? kind,
    String? query,
    FilmOrder order = FilmOrder.title,
    String? after,
    int? limit,
  }) => api.isDisplay
      ? _calls.displayVideo(
          kind: kind?.wire,
          query: query,
          order: order.name,
          after: after,
          limit: limit,
        )
      : _calls.getVideo(
          kind: kind?.wire,
          query: query,
          order: order.name,
          after: after,
          limit: limit,
        );

  Future<List<VideoCard>> find(String asked) async =>
      offline || (_asked != null && !any)
      ? const []
      : (await shelf(query: asked, limit: _found)).works;

  Future<VideoWork> about(String work) => api.isDisplay
      ? _calls.displayVideoWork(work: work)
      : _calls.getVideoWork(work: work);

  Future<VideoCards> _continue() =>
      api.isDisplay ? _calls.displayVideoContinue() : _calls.getVideoContinue();

  Future<void> look({bool again = false}) {
    final asked = _asked;
    if (offline || _closed) return Future.value();
    if (!again && asked != null && asked.elapsed < _fresh) {
      return Future.value();
    }
    return _asking ??= _look().whenComplete(() => _asking = null);
  }

  Future<void> lookAfresh() async {
    await _asking;
    await look(again: true);
  }

  static void expectMore(Api api) => _open[api]?._await(_pauses);

  void _await(List<int> pauses) {
    _next?.cancel();
    if (_closed || pauses.isEmpty) return;
    _next = Timer(Duration(seconds: pauses.first), () {
      unawaited(look(again: true));
      _await(pauses.sublist(1));
    });
  }

  Future<T> together<T>(Future<T> page, {bool again = false}) async {
    final asked = look(again: again).then((_) {}, onError: (_) {});
    final found = await page;
    await asked.timeout(_patience, onTimeout: () {});
    return found;
  }

  Future<void> _look() async {
    try {
      final (shelf, going) = await (
        this.shelf(order: FilmOrder.added, limit: 20),
        _continue(),
      ).wait;
      if (_closed) return;
      _asked = Stopwatch()..start();
      _films = shelf.films;
      _series = shelf.series;
      _newest = shelf.works;
      _going = _films || _series ? going.works : const [];
      _watchedAt = going.lastWatchedAt;
      _looks++;
      notifyListeners();
    } on ParallelWaitError<Object?, Object?> catch (_) {}
  }

  Future<void> watched(String work, {required bool watched}) async {
    final body = VideoWatchedChange(watched: watched);
    await (api.isDisplay
        ? _calls.displayVideoWatched(work: work, body: body)
        : _calls.setVideoWatched(work: work, body: body));
    await look(again: true);
  }

  Future<void> keepOffTv(String work, {required bool off}) =>
      _calls.setVideoOffTv(
        work: work,
        body: VideoOffTvChange(offTv: off),
      );

  Future<List<VideoWatched>> history({int? before}) async =>
      (await _calls.getVideoHistory(before: before)).watched;

  Future<void> forgetHistory() => _calls.forgetVideoHistory();

  Future<VideoPlay> play(String work, {bool trailer = false}) {
    final body = VideoPlayRequest(
      part: trailer ? VideoPart.trailer : VideoPart.main,
    );
    return api.isDisplay
        ? _calls.displayVideoPlay(work: work, body: body)
        : _calls.playVideo(work: work, body: body);
  }

  Uri addressOf(VideoPlay play) => api.server.resolve(play.address);

  List<FilmSubtitles> besideOf(VideoPlay play) => [
    for (final one in play.subtitles ?? const <VideoSubtitleFile>[])
      (
        id: one.id,
        address: api.server.resolve(one.address),
        name: one.name_,
        language: one.language,
        forced: one.forced ?? false,
        sounds: one.sounds ?? false,
      ),
  ];

  Future<List<VideoSubtitleTrack>> subtitlesOf(Uri film) async {
    try {
      final found = await _calls.playSubtitles(
        part: film.pathSegments.last,
        ticket: film.queryParameters['ticket'],
      );
      return found.tracks;
    } on ApiFailure catch (_) {
      return const [];
    }
  }

  Future<Told> report(String play, Duration at, Duration? length) async {
    final body = VideoReport(
      positionMs: at.inMilliseconds,
      durationMs: length?.inMilliseconds,
    );
    try {
      await (api.isDisplay
          ? _calls.displayVideoReport(play: play, body: body)
          : _calls.reportVideo(play: play, body: body));
      return Told.saved;
    } on ApiFailure catch (failure) {
      return failure.status == 404 ? Told.forgotten : Told.lost;
    }
  }

  Future<void> end(String play) async {
    try {
      await (api.isDisplay
          ? _calls.displayVideoEnd(play: play)
          : _calls.endVideo(play: play));
    } on ApiFailure catch (_) {}
  }

  static int widthFor(double pixels) =>
      widths.firstWhere((one) => one >= pixels, orElse: () => widths.last);

  static String _keyOf(String work, VideoPicture picture, int width) =>
      '$work/${picture.kind.wire}/${picture.version}/$width';

  MemoryImage? drawn(String work, VideoPicture picture, int width) =>
      _drawings[_keyOf(work, picture, width)];

  Future<MemoryImage?> picture(String work, VideoPicture picture, int width) {
    final key = _keyOf(work, picture, width);
    final found = _kept.remove(key);
    if (found != null) return _kept[key] = found;
    while (_weights.values.fold(0, (all, one) => all + one) > _room) {
      final oldest = _weights.keys.first;
      _weights.remove(oldest);
      _drawings.remove(oldest);
      _kept.removeWhere((key, _) => key == oldest);
    }
    return _kept[key] = _line.ask(() => _drawn(key, work, picture, width));
  }

  Future<MemoryImage?> _drawn(
    String key,
    String work,
    VideoPicture picture,
    int width,
  ) async {
    try {
      final reply = await (api.isDisplay
          ? _calls.displayVideoArtwork(
              work: work,
              picture: picture.kind.wire,
              width: width,
              v: picture.version,
            )
          : _calls.getVideoArtwork(
              work: work,
              picture: picture.kind.wire,
              width: width,
              v: picture.version,
            ));
      if (reply.bytes.isEmpty) return null;
      final image = MemoryImage(reply.bytes);
      if (_kept.containsKey(key)) {
        _weights[key] = reply.bytes.length;
        _drawings[key] = image;
      }
      return image;
    } on ApiFailure catch (failure) {
      if (failure.unavailable) _kept.removeWhere((one, _) => one == key);
      return null;
    }
  }

  @override
  void notifyListeners() {
    if (!_closed) super.notifyListeners();
  }

  @override
  void dispose() {
    _closed = true;
    _next?.cancel();
    _kept.clear();
    _weights.clear();
    _drawings.clear();
    super.dispose();
  }
}
