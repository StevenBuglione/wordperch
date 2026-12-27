import 'dart:convert';

import 'package:flutter/foundation.dart' show ValueNotifier;

import 'api.dart';
import 'device_storage.dart';
import 'native_settings.dart'
    if (dart.library.js_interop) 'web_settings.dart'
    as host;
import 'offline/storage.dart';
import 'progress.dart';
import 'which_reading.dart';

typedef WaitingPlace = ({
  String edition,
  String href,
  int offset,
  int revision,
  int at,
  WhichReading reading,
});

class WaitingPlaces {
  WaitingPlaces(this.api, this.reader, {DateTime Function()? now})
    : _now = now ?? DateTime.now,
      _device = DeviceStorage.ephemeral,
      _key =
          'reader.waiting.${ownerKey(api.server, reader, display: api.isDisplay)}';
  final Api api;
  final String reader;
  final DateTime Function() _now;
  final DeviceStorage? _device;
  final String _key;
  final open = <String>{};
  final arrived = ValueNotifier<({String book, int times})?>(null);
  Map<String, WaitingPlace>? _all;
  Future<void> _writing = Future.value();
  bool _sending = false;
  int _behind = 0;

  int get _own => _now().millisecondsSinceEpoch ~/ 1000;
  int get _seconds => _own + _behind;
  void serverTime(int? seconds) {
    if (seconds != null) _behind = seconds - _own;
  }

  static bool wins(WaitingPlace waiting, Checkpoint? server) =>
      server == null ||
      waiting.reading.begins ||
      server.revision == waiting.revision ||
      (server.at ?? 0) <= waiting.at;

  Future<Map<String, WaitingPlace>> _read() async {
    if (_all case final known?) return known;
    var found = <String, WaitingPlace>{};
    try {
      final data = await (_device?.read ?? host.read)([_key]);
      final rows = jsonDecode(data[_key] ?? '{}') as Map;
      found = {
        for (final MapEntry(:key, :value) in rows.entries)
          key as String: _place(value as Map),
      };
    } on Object catch (_) {}
    return _all ??= found;
  }

  static WaitingPlace _place(Map<dynamic, dynamic> row) => (
    edition: row['edition'] as String,
    href: row['href'] as String,
    offset: row['offset'] as int,
    revision: row['revision'] as int,
    at: row['at'] as int,
    reading: readingIn(row.cast()),
  );

  Future<void> _write() {
    final rows = jsonEncode({
      for (final MapEntry(:key, value: place) in _all!.entries)
        key: {
          'edition': place.edition,
          'href': place.href,
          'offset': place.offset,
          'revision': place.revision,
          'at': place.at,
          ...place.reading.kept,
        },
    });
    return _writing = _writing.then((_) async {
      try {
        await (_device?.write ?? host.write)({_key: rows});
      } on Object catch (_) {}
    });
  }

  Future<WaitingPlace?> of(String book) async => (await _read())[book];

  Future<void> keep(
    String book, {
    required String edition,
    required String href,
    required int offset,
    required int revision,
    WhichReading reading = anyReading,
  }) async {
    (await _read())[book] = (
      edition: edition,
      href: href,
      offset: offset,
      revision: revision,
      at: _seconds,
      reading: reading,
    );
    await _write();
  }

  Future<void> sent(String book, {String? href, int? offset}) async {
    final all = await _read(), place = all[book];
    if (place == null) return;
    if (href != null && (place.href != href || place.offset != offset)) return;
    all.remove(book);
    await _write();
    arrived.value = (book: book, times: (arrived.value?.times ?? 0) + 1);
  }

  Future<void> send() async {
    if (_sending) return;
    _sending = true;
    try {
      for (final book in (await _read()).keys.toList()) {
        if (!open.contains(book)) await _send(book);
      }
    } on ApiFailure catch (_) {
    } finally {
      _sending = false;
    }
  }

  Future<void> _send(String book) async {
    final place = _all![book];
    if (place == null) return;
    final progress = Progress(api, place.edition, reader);
    Future<SaveResult> save(int revision) => progress.save(
      href: place.href,
      offset: place.offset,
      revision: revision,
      reading: place.reading,
    );
    try {
      final result = await save(place.revision);
      final there = result.current;
      if (result.moved &&
          place.reading.isOver(progress.began, revision: place.revision)) {
        return;
      }
      if (result.moved && there != null && wins(place, there)) {
        await save(there.revision);
      }
    } on ApiFailure catch (e) {
      if (e.unavailable || e.signedOut) rethrow;
    }
    if (_all![book] == place) await sent(book);
  }
}
