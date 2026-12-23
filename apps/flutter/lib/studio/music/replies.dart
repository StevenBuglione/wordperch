import 'dart:convert';
import 'dart:typed_data';

import 'package:http/http.dart' as http;

import '../../data/api.dart';
import 'art.dart';
import 'sample.dart';

class SampleMusic {
  SampleMusic({this.step, this.owner = false});
  final String? step;
  final bool owner;

  static const files = 'wordperch-music-files', speakers = 'sample-speakers';
  static final _covers = <String, Future<Uint8List>>{};
  static final _tone = Uint8List(4096);

  List<String> get chapters => bookChapters;
  bool get _elsewhere => const {'speaker', 'places', 'gone'}.contains(step);
  bool get _empty => const {'emptyReader', 'emptyOwner', 'none'}.contains(step);
  String get source => _elsewhere ? speakers : files;

  late Json? _book = _empty || step == 'choose'
      ? null
      : _choice(step == 'bare' ? 'b-tape' : 'a-0');
  late bool _on = _book != null;
  late final _own = <String, Json>{
    if (_book != null && step != 'bare') ...{
      'c': _choice('a-6'),
      'f': {'kind': 'none', 'available': true},
      'g': _choice('a-3'),
    },
  };
  late String? _place = _elsewhere ? 'kitchen' : null;
  late bool _playing = _place != null && step != 'gone';
  int _volume = 42;
  late final _folders = <Json>[
    if (step != 'none') ...[
      _folder('Albums', ready: 1284),
      _folder('Old drive', problem: 'folder_unavailable'),
      _folder('Piano', ready: 212, waiting: 428),
    ],
  ];
  Set<String> _readers = {'u', 'mae', 'jory'};

  static Json _folder(
    String name, {
    int ready = 0,
    int waiting = 0,
    String? problem,
  }) => {
    'id': name,
    'directory': name,
    'ready': ready,
    'waiting': waiting,
    'unreadable': 0,
    'lookedAt': 1,
    'problem': ?problem,
  };

  Json _choice(String id) {
    final item = _item(id)!;
    return {
      'kind': item['kind'],
      'source': source,
      'item': id,
      'title': item['title'],
      'available': true,
    };
  }

  static Music? _album(String id) {
    if (id == 'b-tape') return untitledTape;
    final parts = id.split('-');
    final at = int.tryParse(parts.elementAtOrNull(1) ?? '');
    return at == null || at >= albums.length ? null : albums[at];
  }

  static Json _track(int album, int at) => {
    'id': 't-$album-$at',
    'kind': 'track',
    'title': albums[album].tracks[at].title,
    'details': {
      'artist': ?albums[album].artist,
      'album': albums[album].title,
      'track': at + 1,
      'seconds': albums[album].tracks[at].seconds,
    },
  };

  static Json _playlist(int at) => {
    'id': 'p-$at',
    'kind': 'playlist',
    'title': playlists[at].title,
    'details': {
      'seconds': playlists[at].of.fold(0, (sum, a) => sum + a.seconds),
    },
  };

  static Json? _item(String id) {
    if (id == 'b-tape') {
      return {'id': id, 'kind': 'track', 'title': untitledTape.title};
    }
    final parts = id.split('-');
    final at = int.tryParse(parts.elementAtOrNull(1) ?? '');
    if (at == null) return null;
    return switch (parts.first) {
      'a' when at < albums.length => {
        'id': id,
        'kind': 'album',
        'title': albums[at].title,
        'details': {
          'artist': ?albums[at].artist,
          'year': ?albums[at].year,
          'seconds': albums[at].seconds,
        },
      },
      'p' when at < playlists.length => _playlist(at),
      't' when parts.length == 3 => _track(at, int.parse(parts[2])),
      _ => null,
    };
  }

  static List<Json> _inside(String id) {
    if (id == 'b-tape') return [_item(id)!];
    final parts = id.split('-'), at = int.parse(parts[1]);
    return [
      if (parts.first == 'a')
        for (final (n, _) in albums[at].tracks.indexed) _track(at, n)
      else if (parts.first == 'p')
        for (final album in playlists[at].of)
          for (final (n, _) in album.tracks.indexed)
            _track(albums.indexOf(album), n),
    ];
  }

  List<Json> _list(Map<String, String> query) {
    if (_empty) return const [];
    final everything = [
      for (var i = 0; i < albums.length; i++) _item('a-$i')!,
      for (var i = 0; i < playlists.length; i++) _playlist(i),
      for (final (i, album) in albums.indexed)
        for (final (n, _) in album.tracks.indexed) _track(i, n),
    ];
    final words = query['q']?.toLowerCase() ?? '';
    bool named(Json item) {
      final details = item['details'] as Json;
      return [
        item['title'],
        if (item['kind'] == 'album') details['artist'],
      ].any((part) => part.toString().toLowerCase().contains(words));
    }

    return switch (query['view']) {
      'playlists' => everything.where((e) => e['kind'] == 'playlist').toList(),
      'tracks' => everything.where((e) => e['kind'] == 'track').toList(),
      'search' => everything.where(named).toList(),
      'inside' => _inside(query['inside']!),
      _ => everything.where((e) => e['kind'] == 'album').toList(),
    };
  }

  Json get _sources => {
    'sources': [
      {
        'id': source,
        'name': _elsewhere ? 'Speakers at home' : 'Your music',
        'destination': 'your server',
        'paidBy': 'NOBODY',
        'can': {
          'streams': true,
          'controls': _elsewhere,
          'lists': ['albums', 'playlists', 'tracks'],
          'searches': true,
          'artwork': step != 'bare',
          'metadata': step != 'bare',
          'destinations': _elsewhere,
          'actions': _elsewhere
              ? ['play', 'pause', 'next', 'seek', 'volume']
              : <String>[],
        },
      },
    ],
  };

  Json get _music => {
    'on': _on,
    'book': ?_book,
    'chapters': [
      for (final MapEntry(:key, :value) in _own.entries)
        {'href': key, 'music': value},
    ],
  };

  Json get _now => {
    'playing': _playing,
    'item': _item('a-0'),
    'track': _track(0, 2),
    'positionSeconds': 97,
    'volume': _volume,
  };

  Json get _places => {
    'destinations': [
      for (final (id, name, busy) in const [
        ('kitchen', 'Kitchen', false),
        ('living', 'Living room', true),
        ('study', 'Study', false),
      ])
        {'id': id, 'name': name, 'chosen': _place == id, 'busy': busy},
    ],
    if (step == 'gone' && _place == 'kitchen') 'lost': 'Kitchen',
  };

  Json get _given => {
    'label': 'Music folders',
    'help':
        'Choose folders with MP3, M4A, FLAC, WAV, Ogg or Opus files. '
        'Playlists in them work too.',
    'reachable': true,
    'folders': _folders,
    'available': ['Audiobooks', 'Radio recordings', 'Sound effects'],
  };

  Json get _admin => {
    'sources': [
      if (step != 'noPlugin')
        {
          'id': files,
          'name': 'Music files',
          'readers': _readers.toList(),
          'folders': _given,
        },
    ],
  };

  http.Response _json(Object data, [int status = 200]) => http.Response.bytes(
    utf8.encode(jsonEncode(data)),
    status,
    headers: {'content-type': 'application/json'},
  );

  Future<http.Response?> reply(String path, http.Request request) async {
    final parts = path.split('/');
    final body = request.body.startsWith('{')
        ? jsonDecode(request.body) as Json
        : const <String, dynamic>{};
    if (path == 'me/music') return _json(_sources);
    if (path == 'admin/readers') {
      return _json({
        'readers': [
          for (final (id, name) in const [
            ('u', 'A reader'),
            ('mae', 'Mae'),
            ('jory', 'Jory'),
            ('sam', 'Sam'),
            ('guest', 'Guest'),
          ])
            {'id': id, 'name': name, 'active': true},
        ],
      });
    }
    if (path.startsWith('admin/plugins/$files/')) {
      if (request.method == 'POST' && body['directory'] is String) {
        _folders.add({
          ..._folder(body['directory'] as String),
          'lookedAt': null,
        });
      } else if (request.method == 'DELETE') {
        _folders.removeWhere(
          (folder) => folder['id'] == Uri.decodeComponent(parts.last),
        );
      }
      return _json(_given);
    }
    if (path.startsWith('admin/music')) {
      if (body['readers'] case final List<dynamic> readers) {
        _readers = readers.cast<String>().toSet();
      }
      return _json(_admin);
    }
    if (parts case ['me', 'music', _, final what, ...final rest]) {
      return _source(what, rest, request, body);
    }
    if (parts case ['me', 'books', _, 'music', ...final rest]) {
      if (rest.isNotEmpty) {
        return _json({'changed': true, 'started': _elsewhere});
      }
      if (request.method == 'PUT') _change(body);
      return _json(_music);
    }
    return null;
  }

  void _change(Json body) {
    final choice = switch (body['set']) {
      'music' => _choice(body['item'] as String),
      'none' => <String, dynamic>{'kind': 'none', 'available': true},
      _ => null,
    };
    if (body['chapters'] case final List<dynamic> hrefs) {
      for (final href in hrefs.cast<String>()) {
        if (choice == null) {
          final _ = _own.remove(href);
        } else {
          _own[href] = choice;
        }
      }
    } else if (body.containsKey('set')) {
      _book = choice;
    }
    _on = body['on'] as bool? ?? _on;
  }

  Future<http.Response?> _source(
    String what,
    List<String> rest,
    http.Request request,
    Json body,
  ) async {
    switch (what) {
      case 'items':
        if (rest.isEmpty) {
          return _json({'items': _list(request.url.queryParameters)});
        }
        final id = rest.first;
        if (rest.length == 1) {
          final item = _item(id);
          return item == null
              ? _json({'code': 'music_not_found'}, 404)
              : _json(item);
        }
        if (rest.last == 'artwork') return _artwork(id);
        return http.Response.bytes(
          _tone,
          206,
          headers: {
            'content-type': 'audio/mpeg',
            'content-range': 'bytes 0-4095/4096',
          },
        );
      case 'player':
        if (step == 'gone' && _place == 'kitchen') {
          return _json({'code': 'music_destination_gone'}, 409);
        }
        switch (body['action']) {
          case 'play':
            _playing = true;
          case 'pause':
            _playing = false;
          case 'volume':
            _volume = body['volume'] as int;
        }
        return _json(_now);
      case 'destination' || 'destinations':
        if (request.method == 'DELETE') _place = null;
        if (body['destination'] case final String id) _place = id;
        if (request.method != 'GET') _playing = false;
        return _json(_places);
    }
    return null;
  }

  Future<http.Response> _artwork(String id) async {
    final music = id.startsWith('p-')
        ? playlists[int.parse(id.split('-')[1])].of.first
        : _album(id);
    if (music?.art == null) return http.Response('', 204);
    final bytes = await (_covers[music!.title] ??= paintCover(music));
    return http.Response.bytes(
      bytes,
      200,
      headers: {'content-type': 'image/png'},
    );
  }
}
