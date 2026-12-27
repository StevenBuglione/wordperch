import 'dart:convert';
import 'dart:io';

import 'package:flutter/foundation.dart';
import 'package:http/http.dart' as http;
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/films.dart';
import 'package:wordperch_playground/data/watching.dart';
import 'package:wordperch_playground/domain/search_words.dart';

const _minute = 60000;

class FilmServer {
  FilmServer({this.films = true, this.series = true, this.art});
  bool films, series;
  final String? art;
  bool offTv = false, remembers = false;
  int? lastWatched;
  String? _following;
  String? refuses;
  String mediaType = 'video/mp4';
  String? picture = 'h264';
  List<String> sounds = const ['aac'];
  final seen = <(String, DateTime)>[];
  int refusesWith = 409;
  int _plays = 0;
  final forgotten = <String>{};
  bool bookAway = false;
  final asked = <String>[], sought = <String>[];
  final reports = <(String, Json)>[];
  final states = <Json>[];
  final sent = <String>[];
  final _waiting = <Json>[];
  Json? tv;
  int _news = 0;

  void asks(String action) =>
      _waiting.add({'id': 'ask-${_news++}', 'action': action});

  void shows(Json next) {
    tv = {'deviceId': 'den', 'device': 'Living Room TV', 'live': true, ...next};
    _news++;
  }

  void watches({
    String work = 'lamp',
    bool playing = true,
    bool saved = false,
    int minute = 64,
  }) {
    final about = card(work);
    final within = about['within'] as Json?;
    shows({
      'mode': 'film',
      'playing': playing,
      'saved': saved,
      'can': ['watch', 'seek', 'settle', 'back', 'forward', 'tracks', 'key'],
      'film': {
        'work': work,
        'title': about['title'],
        'series': ?within?['title'],
        'positionMs': minute * _minute,
        'durationMs': about['durationMs'],
        'sounds': [
          {'id': '0', 'language': 'eng'},
          {'id': '1', 'language': 'spa'},
        ],
        'subtitles': [
          {'id': '0', 'language': 'eng'},
        ],
        'sound': '0',
      },
    });
  }

  final places = <String, Json>{
    'lamp': _place(64, 112, device: 'iPhone'),
    'light': _place(21, 128, device: 'Living Room TV'),
    'brass-3': _place(19, 48, device: 'Living Room TV'),
    'brass-1': _place(0, 52, watched: true),
    'brass-2': _place(0, 47, watched: true),
  };

  static Json _place(
    int at,
    int whole, {
    bool watched = false,
    String? device,
  }) => {
    'positionMs': at * _minute,
    'durationMs': whole * _minute,
    'going': at > 0,
    'watched': watched,
    'changedAt':
        DateTime.now()
            .subtract(const Duration(hours: 20))
            .millisecondsSinceEpoch ~/
        1000,
    'device': ?device,
  };

  static const _titles = {
    'lamp': ('The Lamp Room', 2019, 'Mystery', 112),
    'tide': ('Tide', 2022, 'Drama', 97),
    'light': ('The Last Light', 2021, 'Science Fiction', 128),
    'snow': ('Above the Snow Line', 2017, 'Adventure', 121),
    'key': ('The Second Key', 2015, 'Crime', 104),
    'harbour': ('Harbour Lights', 2020, 'Romance', 109),
    'salt': ('The Salt Road', 2018, 'Adventure', 134),
    'doors': ('Nine Doors', 2024, 'Thriller', 101),
    'brass': ('The Brass Hour', 2023, 'Fantasy', 48),
  };
  static const _about = {
    'lamp':
        'A keeper’s daughter comes back to the island to sell the lighthouse, '
        'and finds the lamp still being lit every night by someone nobody in '
        'the village will name.',
    'brass':
        'In a city that runs on one great clock, a clockmaker’s apprentice '
        'learns that somebody has been stealing minutes, and that she has '
        'been spending them.',
  };
  static const episodes = [
    ('The Apprentice', 52),
    ('Eleven Minutes', 47),
    ('Borrowed Time', 48),
    ('The Night Shift', 50),
    ('Noon', 55),
  ];
  static const scenes = [
    ('The Crossing', 0),
    ('Somebody’s Lamp', 16),
    ('The Keeper’s Book', 34),
    ('Low Water', 51),
    ('What Ines Saw', 68),
    ('The Storm', 85),
    ('Morning', 104),
  ];

  static List<Json> _pictures(List<String> kinds) => [
    for (final kind in kinds) {'kind': kind, 'version': '1'},
  ];

  Json film(String key) {
    final (title, year, _, minutes) = _titles[key]!;
    return {
      'work': key,
      'kind': key == 'brass' ? 'series' : 'film',
      'title': title,
      'year': year,
      if (key != 'brass') 'durationMs': minutes * _minute,
      'pictures': _pictures(['poster', 'backdrop']),
      'place': ?places[key],
    };
  }

  Json episode(int number, [int season = 1]) {
    final (title, minutes) = episodes[number - 1];
    final work = season == 1 ? 'brass-$number' : 'brass-$season-$number';
    return {
      'work': work,
      'kind': 'episode',
      'title': title,
      'durationMs': minutes * _minute,
      'pictures': _pictures(['still']),
      'place': ?places[work],
      'within': {
        'series': 'brass',
        'title': 'The Brass Hour',
        'season': season,
        'episode': number,
      },
    };
  }

  static List<Json> get _marks => [
    for (final (title, at) in scenes) {'startMs': at * _minute, 'title': title},
  ];

  Json card(String work) => switch (work.split('-')) {
    [_, final number] => episode(int.parse(number)),
    [_, final season, final number] => episode(
      int.parse(number),
      int.parse(season),
    ),
    _ => film(work),
  };

  Json _work(String work) {
    final within = work.contains('-');
    final base = work.split('-').first;
    return {
      'card': card(work),
      'summary': ?_about[base],
      'genres': [_titles[base]!.$3],
      'trailer': !within && base != 'tide',
      if (work != 'brass')
        'file': {
          'mediaType': mediaType,
          'width': 1920,
          'height': 1080,
          'picture': ?picture,
          'sounds': sounds,
        },
      'marks': work == 'lamp' ? _marks : const <Json>[],
      'books': [
        if (base == 'lamp' || base == 'brass')
          {
            'book': '1',
            'title': _titles[base]!.$1,
            'author': 'Ines Calloway',
            'relation': 'adaptation',
          },
      ],
      'seasons': [
        if (work == 'brass')
          for (final season in [1, 2])
            {
              'work': 'brass-s$season',
              'number': season,
              'title': 'Season $season',
              'episodes': [
                for (var i = 1; i <= (season == 1 ? 5 : 2); i++)
                  episode(i, season),
              ],
            },
      ],
      if (work == 'brass') 'next': 'brass-3',
      'offTv': offTv,
    };
  }

  static http.Response _say(Object body, [int status = 200]) =>
      http.Response.bytes(
        utf8.encode(jsonEncode(body)),
        status,
        headers: {'content-type': 'application/json'},
      );

  Map<String, Object> get replies => {'*': answer};

  http.Response? answer(http.BaseRequest request) {
    final path = request.url.pathSegments.skip(2).toList();
    if (path.firstOrNull == 'display') path.removeAt(0);
    final sent = switch (request) {
      http.Request(:final body) when body.isNotEmpty =>
        jsonDecode(body) as Json,
      _ => const <String, dynamic>{},
    };
    return switch (path) {
      ['books', '1', 'detail'] when bookAway => http.Response(
        '{"code":"book_unavailable"}',
        404,
        headers: {'content-type': 'application/json'},
      ),
      ['me', 'video', ...final rest] => _video(request, rest, sent),
      ['me', 'books', _, 'screen'] => _say({
        'films': [
          if (films)
            {
              'work': 'lamp',
              'kind': 'film',
              'title': 'The Lamp Room',
              'year': 2019,
              'relation': 'adaptation',
              'trailer': true,
              'watchable': true,
              'pictures': _pictures(['poster', 'backdrop']),
            },
        ],
      }),
      ['state'] when request.method == 'PUT' => _shown(sent),
      ['commands'] => _commands(request.url.queryParameters['after']),
      ['devices', 'now'] => _say({
        'version': 'v-$_news',
        'devices': [?tv],
      }),
      ['devices', 'den', 'commands'] => _told('${sent['action']}'),
      _ => null,
    };
  }

  http.Response _shown(Json state) {
    states.add(state);
    return http.Response('', 204);
  }

  http.Response _commands(String? after) {
    final done = _waiting.indexWhere((one) => one['id'] == after);
    _waiting.removeRange(0, done + 1);
    return _say({
      'commands': [..._waiting],
      'server': 'one',
      'takes': ['showing', 'handoff', 'card', 'film'],
    });
  }

  http.Response _told(String action) {
    sent.add(action);
    if (action == 'settle') {
      watches(
        work: (tv!['film'] as Json)['work'] as String,
        playing: false,
        saved: true,
        minute: 70,
      );
    }
    return http.Response('', 202);
  }

  http.Response? _video(
    http.BaseRequest request,
    List<String> path,
    Json sent,
  ) {
    asked.add('${request.method} ${path.join('/')}');
    return switch (path) {
      [] => _say(
        _shelf(
          request.url.queryParameters['kind'],
          request.url.queryParameters['query'],
        ),
      ),
      ['continue'] => _say({
        'works': [
          if (_following case final work?) card(work),
          for (final work in ['lamp', 'brass-3', 'light'])
            if (places[work]?['going'] == true) card(work),
        ],
        'lastWatchedAt': ?lastWatched,
      }),
      ['history'] => _history(request),
      ['works', final work] => _say(_work(work)),
      ['works', final work, 'artwork', final picture] => _drawn(work, picture),
      ['works', final work, 'play'] => _play(work, sent),
      ['works', final work, 'watched'] => _watched(work, sent),
      ['works', _, 'off-tv'] => _off(sent),
      ['plays', final play, 'report'] => _report(play, sent),
      ['plays', _] => http.Response('', 204),
      _ => null,
    };
  }

  http.Response _history(http.BaseRequest request) {
    if (request.method == 'DELETE') {
      seen.clear();
      return http.Response('', 204);
    }
    final before = int.tryParse('${request.url.queryParameters['before']}');
    int seconds(DateTime at) => at.millisecondsSinceEpoch ~/ 1000;
    return _say({
      'watched': [
        for (final (work, at)
            in seen
                .where((one) => before == null || seconds(one.$2) < before)
                .take(3))
          {
            'card': card(work),
            'startedAt': seconds(at),
            'endedAt': seconds(at) + 60,
          },
      ],
    });
  }

  Json _shelf(String? kind, String? query) {
    if (query != null) sought.add(query);
    return {
      'films': films,
      'series': series,
      'works': [
        for (final key in _titles.keys)
          if (key == 'brass'
              ? series && kind != 'film'
              : films && kind != 'series')
            if (query == null || wordsFind(query, [_titles[key]!.$1]))
              film(key),
      ],
    };
  }

  http.Response _drawn(String work, String picture) {
    final from = art, base = work.split('-').first;
    if (from == null) return http.Response('', 404);
    final kind = picture == 'poster' ? 'poster' : 'still';
    return http.Response.bytes(
      File('$from/$base-$kind.jpg').readAsBytesSync(),
      200,
    );
  }

  http.Response _play(String work, Json sent) {
    if (refuses case final code?) {
      return _say({'error': code, 'code': code, 'message': code}, refusesWith);
    }
    final trailer = sent['part'] == 'trailer';
    final number = work.startsWith('brass-') && work.split('-').length == 2
        ? int.parse(work.split('-')[1])
        : null;
    return _say({
      'play': 'play-$work-${_plays++}',
      'address': '/api/v2/video/$work.mp4',
      'mediaType': 'video/mp4',
      'startMs': trailer ? 0 : places[work]?['positionMs'] ?? 0,
      'durationMs': trailer ? 90000 : places[work]?['durationMs'],
      'reportEverySeconds': 15,
      'marks': work == 'lamp' && !trailer ? _marks : const <Json>[],
      if (!trailer && number != null && number < episodes.length)
        'next': episode(number + 1),
    });
  }

  http.Response _report(String play, Json sent) {
    if (forgotten.contains(play)) return http.Response('', 404);
    reports.add((play, sent));
    if (remembers) _remember(play.split('-').sublist(1).reversed.skip(1), sent);
    return http.Response('', 204);
  }

  void _remember(Iterable<String> work, Json sent) {
    final at = (sent['positionMs'] as int) ~/ _minute;
    final whole = (sent['durationMs'] as int) ~/ _minute;
    final over = at * 100 >= whole * 95;
    places[work.toList().reversed.join('-')] = _place(
      over ? 0 : at,
      whole,
      watched: over,
      device: 'iPhone',
    );
    final number = int.tryParse(work.first);
    _following = over && number != null ? 'brass-${number + 1}' : null;
    lastWatched = over && _following == null
        ? null
        : DateTime.now().millisecondsSinceEpoch ~/ 1000;
  }

  http.Response _watched(String work, Json sent) {
    places[work] = _place(0, 100, watched: sent['watched'] == true);
    return http.Response('', 204);
  }

  http.Response _off(Json sent) {
    offTv = sent['offTv'] == true;
    return http.Response('', 204);
  }
}

FilmTrack track(
  String id,
  String? name,
  String? language, {
  bool forced = false,
  bool sounds = false,
}) => (id: id, name: name, language: language, forced: forced, sounds: sounds);

class PretendPlayer extends ChangeNotifier implements FilmPlayer {
  PretendPlayer({this.sounds = const [], this.subtitles = const []});
  final opened = <Uri>[];
  final heard = <String>[];
  List<FilmSubtitles> beside = const [];
  @override
  final List<FilmTrack> sounds, subtitles;
  @override
  FilmState state = FilmState.opening;
  @override
  Duration at = Duration.zero;
  @override
  Duration? length = const Duration(minutes: 112);
  @override
  String? sound, subtitle, line;
  bool closed = false;
  @override
  bool silent = false;

  void becomes(FilmState next, {Duration? at, String? line}) {
    state = next;
    this.at = at ?? this.at;
    this.line = line;
    notifyListeners();
  }

  @override
  Future<void> open(
    Uri address, {
    required Duration start,
    List<FilmSubtitles> beside = const [],
    bool plays = true,
  }) async {
    this.beside = beside;
    opened.add(address);
    closed = false;
    becomes(plays ? FilmState.playing : FilmState.paused, at: start);
  }

  @override
  Future<void> play() async => becomes(FilmState.playing);
  @override
  Future<void> pause() async => becomes(FilmState.paused);
  @override
  Future<void> seek(Duration at) async {
    heard.add('seek ${at.inSeconds}');
    this.at = at;
    notifyListeners();
  }

  @override
  Future<void> chooseSound(String id) async {
    sound = id;
    notifyListeners();
  }

  @override
  Future<void> chooseSubtitles(String? id) async {
    subtitle = id;
    notifyListeners();
  }

  @override
  Future<void> close() async => closed = true;
}
