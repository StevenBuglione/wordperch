import 'dart:typed_data';

import 'api.dart';
import 'api/calls.g.dart';
import 'api/models.g.dart';

export 'api/models.g.dart'
    show
        AdminMusic,
        AdminMusicSource,
        BookMusic,
        BookMusicChange,
        BookMusicSet,
        MusicAction,
        MusicCapabilities,
        MusicChoice,
        MusicChoiceKind,
        MusicCommand,
        MusicDestination,
        MusicDestinations,
        MusicItem,
        MusicItemKind,
        MusicPage,
        MusicPlaying,
        MusicSource;

Future<void> letOwnerListen(Api api, String source) async {
  final calls = ApiCalls(api);
  final sources = (await calls.getAdminMusic()).sources;
  final found = sources.where((known) => known.id == source).firstOrNull;
  if (found == null) return;
  String? me;
  try {
    me = (await api.get(Operation.currentOwner))['id'] as String?;
  } on ApiFailure catch (_) {}
  if (me == null || found.readers.contains(me)) return;
  await calls.setAdminMusicReaders(
    source: source,
    body: MusicReaders(readers: [...found.readers, me]),
  );
}

typedef TrackPart = ({Uint8List bytes, int length, String type, String? tag});

TrackPart trackPart(Reply reply, int from) {
  final range = RegExp(
    r'^bytes (\d+)-\d+/(\d+)$',
  ).firstMatch(reply.headers['content-range'] ?? '');
  if (reply.status != 206 ||
      range == null ||
      int.parse(range[1]!) != from ||
      reply.bytes.isEmpty) {
    throw const ApiFailure(502, 'invalid_response');
  }
  return (
    bytes: reply.bytes,
    length: int.parse(range[2]!),
    type: reply.type ?? 'application/octet-stream',
    tag: reply.headers['etag'],
  );
}

class MusicShelf {
  MusicShelf(this.api);
  final Api api;
  late final _calls = ApiCalls(api);
  static const _covers = 96, _facts = 400;
  final _pictures = <(String, String, int), Future<Uint8List?>>{};
  final _known = <(String, String), Future<MusicItem?>>{};

  Future<List<MusicSource>> sources() async {
    try {
      return (await _calls.getMeMusic()).sources;
    } on ApiFailure catch (failure) {
      if (failure.status == 404 || failure.status == 403) return const [];
      rethrow;
    }
  }

  Future<MusicPage> of(String source, MusicItemKind kind, {String? cursor}) =>
      _page(source, '${kind.wire}s', cursor: cursor);
  Future<MusicPage> inside(String source, String item, {String? cursor}) =>
      _page(source, 'inside', inside: item, cursor: cursor);
  Future<MusicPage> search(String source, String words, {String? cursor}) =>
      _page(source, 'search', q: words, cursor: cursor);

  Future<MusicPage> _page(
    String source,
    String view, {
    String? q,
    String? inside,
    String? cursor,
  }) => _calls.getMeMusicItems(
    source: source,
    view: view,
    q: q,
    inside: inside,
    cursor: cursor,
  );

  Future<MusicItem> item(String source, String item) =>
      _calls.getMeMusicItem(source: source, item: item);

  Future<MusicItem?> known(String source, String item) {
    if (_known.length >= _facts) _known.clear();
    return _known[(source, item)] ??= _find(source, item);
  }

  Future<MusicItem?> _find(String source, String id) async {
    try {
      return await item(source, id);
    } on ApiFailure catch (failure) {
      if (failure.status != 404) {
        final _ = _known.remove((source, id));
      }
      return null;
    }
  }

  Future<MusicItem?> behind(String source, String playlist) async {
    try {
      final tracks = (await inside(source, playlist)).items;
      final front = tracks.firstOrNull?.details?.album;
      return tracks
          .where((t) => t.details?.album != null && t.details?.album != front)
          .firstOrNull;
    } on ApiFailure catch (_) {
      return null;
    }
  }

  Future<Uint8List?> cover(String source, String item, int size) {
    final key = (source, item, size);
    final known = _pictures.remove(key);
    if (known == null && _pictures.length >= _covers) {
      final _ = _pictures.remove(_pictures.keys.first);
    }
    return _pictures[key] = known ?? _cover(key);
  }

  Future<Uint8List?> _cover((String, String, int) key) async {
    try {
      final reply = await _calls.getMeMusicArtwork(
        source: key.$1,
        item: key.$2,
        size: key.$3,
      );
      return reply.bytes.isEmpty ? null : reply.bytes;
    } on ApiFailure catch (failure) {
      if (failure.unavailable || failure.status == 429) {
        final _ = _pictures.remove(key);
      }
      return null;
    }
  }

  Future<TrackPart> part(String source, String item, int from, int to) async {
    final reply = await api.call(
      Operation.getMeMusicAudio,
      path: {'source': source, 'item': item},
      span: (from: from, to: to),
    );
    return trackPart(reply, from);
  }

  Uri address(String source, String item) => api.address(
    Operation.getMeMusicAudio,
    path: {'source': source, 'item': item},
  );

  Future<BookMusic> book(String book, String? edition) =>
      _calls.getMeBookMusic(book: book, edition: edition);
  Future<BookMusic> change(String book, BookMusicChange change) =>
      _calls.setMeBookMusic(book: book, body: change);
  Future<MusicFollowed> follow(
    String book,
    String edition,
    String from,
    String to,
  ) => _calls.followMeBookMusic(
    book: book,
    body: MusicChapterChange(edition: edition, from: from, to: to),
  );

  Future<MusicPlaying> now(String source) =>
      _calls.getMeMusicPlayer(source: source);
  Future<MusicPlaying> tell(String source, MusicCommand command) =>
      _calls.commandMeMusicPlayer(source: source, body: command);
  Future<MusicDestinations> places(String source) =>
      _calls.getMeMusicDestinations(source: source);
  Future<MusicDestinations> choose(String source, String place) =>
      _calls.chooseMeMusicDestination(
        source: source,
        body: MusicDestinationChoice(destination: place),
      );
  Future<MusicDestinations> leave(String source) =>
      _calls.leaveMeMusicDestination(source: source);
}
