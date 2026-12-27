import 'dart:async';
import 'dart:convert';

import 'package:flutter/foundation.dart';

import 'api.dart';
import 'api/models.g.dart' show DisplayTurn;
import 'native_session.dart';
import 'offline/kept_covers.dart';
import 'offline/storage.dart' show ownerKey;

@immutable
class TvPerson {
  const TvPerson(
    this.place,
    this.id,
    this.name, {
    required this.device,
    required this.asks,
  });
  final int place;
  final String id, name, device;
  final bool asks;

  static TvPerson? read(Object? saved) => switch (saved) {
    {
      'place': final int place,
      'id': final String id,
      'name': final String name,
      'device': final String device,
      'asks': final bool asks,
    } =>
      TvPerson(place, id, name, device: device, asks: asks),
    _ => null,
  };

  Json get saved => {
    'place': place,
    'id': id,
    'name': name,
    'device': device,
    'asks': asks,
  };
}

enum TurnReply { open, asks, refused, gone }

enum TvStart { again, choose, pair }

class PersonVault implements CookieVault {
  const PersonVault(this.vault, this.place);
  final CookieVault vault;
  final int place;

  static String keyOf(String origin, int place) =>
      place == 0 ? origin : '$origin#$place';

  @override
  Future<String?> read(String origin) => vault.read(keyOf(origin, place));
  @override
  Future<void> write(String origin, String? value) =>
      vault.write(keyOf(origin, place), value);
}

class TvPeople extends ChangeNotifier {
  TvPeople(
    this.vault,
    this.server, {
    required this.open,
    required this.clear,
    this.covers = forgetKeptCovers,
    this.again = const Duration(seconds: 20),
  });
  final CookieVault vault;
  final Uri server;
  final Api Function(SessionCookies cookies) open;
  final Future<void> Function() clear;
  final Future<void> Function({String? owner}) covers;
  final Duration again;
  Future<void> Function()? leaving;
  static const patience = Duration(seconds: 3);

  List<TvPerson> _all = const [];
  final _owed = <int>{};
  int _at = 0;
  int? _from;
  Future<void> _line = Future.value();
  Timer? _later;
  bool _closed = false;

  List<TvPerson> get all => _all;
  bool get adding => _from != null;
  int get place => _at;
  TvPerson? get now => _whoIs(_at);
  TvPerson? get before => _from == null ? null : _whoIs(_from!);
  String get _key => '${server.origin}#people';
  String get secret => PersonVault.keyOf(server.origin, _at);
  SessionCookies cookies(int place) =>
      NativeSession(server.origin, PersonVault(vault, place));

  TvPerson? _whoIs(int place) =>
      _all.where((one) => one.place == place).firstOrNull;

  Future<void> restore() async {
    final saved = await vault.read(_key);
    if (saved == null) return;
    try {
      final all = jsonDecode(saved) as Json;
      _all = [for (final one in all['people'] as List) ?TvPerson.read(one)];
      _at = all['at'] as int;
      _owed.addAll((all['owed'] as List).cast<int>());
    } on Object {
      _all = const [];
      _at = 0;
      _owed.clear();
    }
    unawaited(_settle());
  }

  Future<void> _save() async => vault.write(
    _key,
    jsonEncode({
      'at': _from ?? _at,
      'people': [for (final one in _all) one.saved],
      'owed': [..._owed],
    }),
  );

  Future<T> _inTurn<T>(Future<T> Function() work) {
    final result = _line.then((_) => work());
    _line = result.then<void>((_) {}, onError: (Object _) {});
    return result;
  }

  Future<bool> leave(Duration patience) async {
    final left = await Future.wait([
      for (final place in _places)
        () async {
          final api = open(cookies(place));
          try {
            return await api.leave(patience);
          } finally {
            api.close();
          }
        }(),
    ]);
    return left.every((one) => one);
  }

  Future<Reply> _call(int place, Operation op) async {
    final api = open(cookies(place));
    try {
      return await api.call(op, allow: const {401});
    } finally {
      api.close();
    }
  }

  Future<DisplayTurn?> _take(int place) async {
    final reply = await _call(place, Operation.takeDisplayTurn);
    return reply.status == 401 ? null : DisplayTurn.fromJson(reply.object);
  }

  void _put(int place, DisplayTurn turn) {
    final person = TvPerson(
      place,
      turn.readerId,
      turn.reader,
      device: turn.id,
      asks: turn.askFirst,
    );
    final at = _all.indexWhere((one) => one.place == place);
    _all = [
      for (final one in _all) one.place == place ? person : one,
      if (at < 0) person,
    ];
  }

  Set<int> get _places => {_at, for (final one in _all) one.place};

  void _tell() {
    if (!_closed) notifyListeners();
  }

  Future<TurnReply> take(TvPerson person) => _inTurn(() async {
    await _leaveOwed();
    final turn = await _take(person.place);
    if (turn == null) {
      await _drop(person);
      _tell();
      return TurnReply.gone;
    }
    _put(person.place, turn);
    await _save();
    _tell();
    return turn.open
        ? TurnReply.open
        : turn.refused
        ? TurnReply.refused
        : TurnReply.asks;
  });

  Future<void> refresh() => _inTurn(() async {
    final place = _at;
    if (adding || now == null) return;
    final turn = await _take(place);
    if (turn == null || place != _at) return;
    _put(place, turn);
    await _save();
    _tell();
  }).onError<Object>((_, _) {});

  Future<void> show(TvPerson person) async {
    if (person.place == _at) return;
    await _rest();
    if (person.place == _at) return;
    final from = _at;
    _at = person.place;
    _from = null;
    _owed
      ..remove(_at)
      ..addAll([if (_whoIs(from) != null) from]);
    try {
      await _save();
    } finally {
      await clear();
      _tell();
      unawaited(_settle());
    }
  }

  Future<void> _rest() async {
    try {
      await leaving?.call().timeout(patience);
    } on Object catch (_) {}
  }

  Future<void> add() async {
    if (adding) return;
    await _rest();
    if (adding) return;
    _from = _at;
    _at = _free();
    await vault.write(secret, null);
    _tell();
  }

  void back() {
    final from = _from;
    if (from == null) return;
    _at = from;
    _from = null;
    _tell();
  }

  int _free() {
    final taken = {for (final one in _all) one.place, ..._owed, ?_from};
    var place = 0;
    while (taken.contains(place)) {
      place++;
    }
    return place;
  }

  Future<void> met() async {
    try {
      await _inTurn(_meet);
    } on ApiFailure catch (failure) {
      if (failure.status != 404) _wait(met);
    } on Object catch (_) {
      _wait(met);
    }
  }

  Future<void> _meet() async {
    final place = _at;
    final turn = await _take(place);
    if (turn == null || place != _at) return;
    _put(place, turn);
    final from = _from;
    _from = null;
    if (from != null && _whoIs(from) != null) _owed.add(from);
    try {
      await _save();
    } finally {
      if (from != null) await clear();
    }
    for (final twin in [
      for (final one in _all)
        if (one.place != place && one.id == turn.readerId) one,
    ]) {
      await _call(twin.place, Operation.disconnectDisplay);
      await _drop(twin);
    }
    _tell();
    unawaited(_settle());
  }

  Future<TvStart> start() async {
    final person = now;
    if (adding || person == null) {
      return adding || _all.isEmpty ? TvStart.pair : TvStart.choose;
    }
    return switch (await take(person)) {
      TurnReply.open => TvStart.again,
      TurnReply.asks || TurnReply.refused => TvStart.choose,
      TurnReply.gone => _all.isEmpty ? TvStart.pair : TvStart.choose,
    };
  }

  Future<void> _drop(TvPerson person) async {
    _all = [
      for (final one in _all)
        if (one.place != person.place) one,
    ];
    _owed.remove(person.place);
    await cookies(person.place).clear();
    await covers(owner: ownerKey(server, person.device, display: true));
    if (person.place == _at) await clear();
    await _save();
  }

  Future<void> _settle() async {
    try {
      await _inTurn(_leaveOwed);
    } on Object catch (_) {
      _wait(_settle);
    }
  }

  Future<void> _leaveOwed() async {
    for (final place in [..._owed]) {
      if (place != _at) await _call(place, Operation.leaveDisplayTurn);
      _owed.remove(place);
      await _save();
    }
  }

  void _wait(Future<void> Function() work) {
    if (_closed) return;
    _later?.cancel();
    _later = Timer(again, () => unawaited(work()));
  }

  Future<(T?, bool)> whoIsHere<T>(T? found, Future<T?> Function() look) async {
    if (found != null) {
      unawaited(met());
      return (found, false);
    }
    final next = await start();
    return (
      next == TvStart.again ? await look() : null,
      next == TvStart.choose,
    );
  }

  Future<void> forget() async {
    for (final place in _places) {
      await vault.write(PersonVault.keyOf(server.origin, place), null);
    }
    await vault.write(_key, null);
  }

  @override
  void dispose() {
    _closed = true;
    _later?.cancel();
    super.dispose();
  }
}
