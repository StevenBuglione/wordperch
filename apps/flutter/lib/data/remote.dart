import 'dart:async';

import 'package:uuid/uuid.dart';

import 'api.dart';
import 'api/calls.g.dart';
import 'api/models.g.dart'
    show DisplayAi, DisplayAskFirst, DisplayTurnAnswer, RemoteCommandInput;
import 'catalog.dart';
import 'notes.dart';
import 'pairing.dart';
import 'watching.dart' show FilmTrack;

bool olderServer(ApiFailure e) => e.status == 404 || e.status == 405;

typedef RemoteTyping = ({String id, String label, String text});
typedef RemoteHanded = ({
  String id,
  String kind,
  String? book,
  String? target,
  String? title,
  String? link,
});

class RemoteFilmNow {
  const RemoteFilmNow(this.data);
  final Json data;
  String get work => data['work'] as String;
  String get title => data['title'] as String;
  String? get series => data['series'] as String?;
  bool get trailer => data['trailer'] == true;
  Duration get at =>
      Duration(milliseconds: (data['positionMs'] as num?)?.toInt() ?? 0);
  Duration? get length => switch (data['durationMs']) {
    final num ms when ms > 0 => Duration(milliseconds: ms.toInt()),
    _ => null,
  };
  List<FilmTrack> _tracks(String name) => [
    for (final one in (data[name] as List?) ?? const [])
      (
        id: (one as Map)['id'] as String,
        name: one['name'] as String?,
        language: one['language'] as String?,
        forced: one['forced'] == true,
        sounds: one['sounds'] == true,
      ),
  ];
  List<FilmTrack> get sounds => _tracks('sounds');
  List<FilmTrack> get subtitles => _tracks('subtitles');
  String? get sound => data['sound'] as String?;
  String? get subtitle => data['subtitle'] as String?;
}

class RemoteNow {
  RemoteNow(this.data);
  final Json data;
  bool can(String skill) => (data['can'] as List?)?.contains(skill) ?? false;
  bool get follows => (data['can'] as List?)?.isNotEmpty ?? false;
  int? get section => (data['section'] as num?)?.toInt();
  int? get percent => (data['percent'] as num?)?.toInt();
  int? get speed => (data['speed'] as num?)?.toInt();
  int? get slowest => (data['slowest'] as num?)?.toInt();
  int? get fastest => (data['fastest'] as num?)?.toInt();
  String? get href => data['href'] as String?;
  int? get offset => (data['offset'] as num?)?.toInt();
  bool get asks => data['asks'] == true;
  bool get askFirst => data['askFirst'] == true;
  bool? get ai => data['ai'] as bool?;
  bool? get aiByUse => data['aiByUse'] as bool?;
  bool get saved => data['saved'] == true;
  bool get bookmarked => data['bookmarked'] == true;
  int get updatedAt => (data['updatedAt'] as num?)?.toInt() ?? 0;
  RemoteTyping? get field => switch (data['field']) {
    {
      'id': final String id,
      'label': final String label,
      'text': final String text,
    } =>
      (id: id, label: label, text: text),
    _ => null,
  };
  String? get showing => data['showing'] as String?;
  RemoteHanded? get handoff => switch (data['handoff']) {
    {'id': final String id, 'kind': final String kind} &&
        final Map<dynamic, dynamic> all =>
      (
        id: id,
        kind: kind,
        book: all['bookId'] as String?,
        target: all['target'] as String?,
        title: all['title'] as String?,
        link: all['link'] as String?,
      ),
    _ => null,
  };
  String get id => data['deviceId'] as String;
  String get name => data['device'] as String;
  String? get mode => data['mode'] as String?;
  bool get live => data['live'] == true;
  bool get playing => data['playing'] == true;
  String? get passage => data['passage'] as String?;
  bool get anchored =>
      reading &&
      passage != null &&
      passage!.isNotEmpty &&
      data['href'] != null &&
      data['passageStart'] != null &&
      data['passageEnd'] != null;
  RemoteFilmNow? get film => switch (data['film']) {
    final Map<dynamic, dynamic> film when live && mode == 'film' =>
      RemoteFilmNow(film.cast()),
    _ => null,
  };
  bool get reading =>
      live && mode != null && mode != 'home' && data['bookId'] != null;
  CatalogBook get book => CatalogBook.fromJson({
    'id': data['bookId'] ?? '',
    'title': data['title'] ?? '',
    'library': '',
  });
  String? get chapter => data['chapter'] as String?;
  String get heard {
    final words = passage?.replaceAll(RegExp(r'\s+'), ' ').trim() ?? '';
    final head = chapter?.trim() ?? '';
    return head.isNotEmpty && words.startsWith('$head ')
        ? words.substring(head.length + 1)
        : words;
  }

  String get label {
    if (!live) {
      return 'Not on right now. Turn the TV on and open WordPerch, and it shows here.';
    }
    if (!reading) {
      return 'On Home. Open a book on the TV, and you can follow it here.';
    }
    if (mode == 'pages') return 'Reading now';
    final text = mode == 'focus' ? 'Focus reading' : 'Listening';
    return playing ? text : '$text, paused';
  }

  int? get number => switch (section) {
    final at? => at + 1,
    null => int.tryParse(chapter?.replaceAll(RegExp('[^0-9]'), '') ?? ''),
  };

  Future<Annotation> note(Annotations notes, String body) {
    if (!anchored || body.trim().isEmpty) {
      throw const ApiFailure(400, 'invalid_anchor');
    }
    final start = data['passageStart'] as int;
    var count = ((data['passageEnd'] as int) - start)
        .clamp(0, passage!.length)
        .clamp(0, 4000);
    if (count > 0 && (passage!.codeUnitAt(count - 1) & 0xfc00) == 0xd800) {
      count--;
    }
    if (count == 0) throw const ApiFailure(400, 'invalid_anchor');
    return notes.add(book.id, {
      'id': const Uuid().v4(),
      'href': data['href'],
      'start': start,
      'end': start + count,
      'quote': passage!.substring(0, count),
      'body': body.trim(),
      'chapter': ?number,
    });
  }
}

class RemoteControl {
  const RemoteControl(this.api);
  final Api api;
  Future<void> command(String id, String action) async {
    await ApiCalls(api).postDevicesIdCommands(
      id: id,
      body: RemoteCommandInput(action: action),
    );
  }

  Future<void> answer(String id, {required bool yes}) =>
      ApiCalls(api).answerDisplayTurn(
        id: id,
        body: DisplayTurnAnswer(yes: yes),
      );

  Future<void> askFirst(String id, {required bool on}) =>
      ApiCalls(api).setDisplayAskFirst(
        id: id,
        body: DisplayAskFirst(on: on),
      );

  Future<void> lendAi(String id, {required bool on, bool? byUse}) =>
      ApiCalls(api).setDisplayAi(
        id: id,
        body: DisplayAi(on: on, byUse: byUse),
      );

  Future<RemoteNow> now(String id) async =>
      RemoteNow(await api.get(Operation.getDevicesIdNow, path: {'id': id}));

  Future<({List<RemoteNow> tvs, String version, String? changed})> waitForNews({
    required String? after,
    String? known,
    required Duration wait,
    bool input = false,
    Completer<void>? cancellation,
  }) async {
    final reply = await api.call(
      Operation.getDevicesNow,
      query: {
        'after': ?after,
        'known': ?known,
        'wait': '${wait.inSeconds}',
        if (input) 'input': '1',
      },
      cancellation: cancellation,
      requestTimeout: wait + const Duration(seconds: 10),
    );
    final body = reply.object;
    return (
      tvs: [
        for (final tv in body['devices'] as List) RemoteNow((tv as Map).cast()),
      ],
      version: body['version'] as String,
      changed: body['changed'] as String?,
    );
  }

  Future<List<RemoteNow>> live() async {
    if (api.isDisplay) return [];
    try {
      final news = await waitForNews(after: null, wait: Duration.zero);
      return [
        for (final tv in news.tvs)
          if (tv.live) tv,
      ];
    } on ApiFailure catch (e) {
      if (!olderServer(e)) rethrow;
      return [
        for (final tv in await askedOneByOne())
          if (tv.live) tv,
      ];
    }
  }

  Future<List<RemoteNow>> askedOneByOne() async {
    final result = <RemoteNow>[];
    for (final device in await Pairing(api).devices()) {
      try {
        result.add(await now(device['id'] as String));
      } on ApiFailure catch (e) {
        if (e.signedOut) rethrow;
      }
    }
    return result;
  }
}
