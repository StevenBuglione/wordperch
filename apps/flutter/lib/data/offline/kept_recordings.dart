import 'dart:convert';
import 'dart:typed_data';

import '../../domain/recording.dart';
import '../api.dart';
import '../api/models.g.dart';
import '../catalog.dart';
import '../plays_here.dart';
import '../which_reading.dart';
import 'kept_item.dart';
import 'sound_files.dart';
import 'storage.dart';

const keptRecordingsKey = 'saved.recordings';

class KeptRecording implements KeptItem {
  KeptRecording(this.data);
  final Json data;

  static KeptRecording begin(
    String owner,
    CatalogBook book,
    AudiobookDetails details, {
    required bool metered,
  }) => KeptRecording({
    'owner': owner,
    'recording': details.audiobook.id,
    'bookId': book.id,
    'title': book.title,
    'author': ?book.author,
    'narrator': ?details.audiobook.narrator,
    'savedAt': DateTime.now().millisecondsSinceEpoch ~/ 1000,
    if (metered) 'metered': true,
    ..._facts(details),
  });

  static Json _facts(AudiobookDetails details) => {
    'version': details.version,
    'bytes': sizeOf(details),
    'lengthMs': details.audiobook.lengthMs,
    'format': onlyFormatOf(details),
  };

  static int sizeOf(AudiobookDetails details) =>
      details.parts.fold(0, (sum, part) => sum + part.bytes);

  static bool valid(Json data) =>
      data['owner'] is String &&
      data['recording'] is String &&
      data['bookId'] is String &&
      data['title'] is String &&
      data['version'] is String &&
      data['bytes'] is int &&
      data['savedAt'] is int;

  @override
  String get id => data['recording'] as String;
  String get owner => data['owner'] as String;
  String get version => data['version'] as String;
  bool get whole => data['whole'] == true;
  bool get metered => data['metered'] == true;
  bool get paused => data['paused'] == true && !whole;
  bool get outdated => data['outdated'] == true;
  @override
  int get bytes => data['bytes'] as int;
  @override
  int get date => data['savedAt'] as int;
  @override
  bool get automatic => false;
  @override
  bool get waiting => data['unsent'] == true;

  Json get tags => {...?data['tags'] as Json?};

  int get revision => data['revision'] as int? ?? 0;
  WhichReading get reading => readingIn(data);
  RecordedPlace? get place => _place(data['place']);
  RecordedPlace? get doubt => _place(data['doubt']);
  static RecordedPlace? _place(Object? kept) => switch (kept) {
    [final int part, final int at] => (part: part, at: at),
    _ => null,
  };

  @override
  CatalogBook get book => CatalogBook.fromJson({
    'id': data['bookId'],
    'title': data['title'],
    'author': data['author'],
    'library': '',
    'recording': {
      'id': id,
      'alone': true,
      'playable': true,
      'latest': true,
      'narrator': ?data['narrator'],
      'lengthMs': ?data['lengthMs'],
      'format': ?data['format'],
    },
  });

  KeptRecording _with(Json changes) => KeptRecording(
    {...data, ...changes}..removeWhere((_, value) => value == null),
  );
}

class StartedRecording implements KeptItem {
  const StartedRecording(this.one, this.share);
  final KeptRecording one;
  final double share;

  @override
  String get id => one.id;
  @override
  CatalogBook get book => one.book;
  @override
  int get bytes => (share * one.bytes).round();
  @override
  int get date => one.date;
  @override
  bool get automatic => false;
  @override
  bool get waiting => one.waiting;
}

class KeptRecordings {
  KeptRecordings(this.store, this.files, this.owner);
  final QueueStore store;
  final SoundFiles files;
  final String owner;
  late final _index = StoredQueue(
    store,
    keptRecordingsKey,
    KeptRecording.valid,
  );

  Future<List<KeptRecording>> all() => _index.update(
    (rows) => [
      for (final row in rows)
        if (row['owner'] == owner) KeptRecording(row),
    ],
  );

  Future<List<KeptRecording>> list() async => [
    for (final one in await all())
      if (one.whole) one,
  ];

  Future<List<StartedRecording>> started() async => [
    for (final one in await all())
      if (!one.whole) StartedRecording(one, await share(one)),
  ];

  Future<KeptRecording?> of(String id) async =>
      (await all()).where((one) => one.id == id).firstOrNull;

  Future<KeptRecording?> whole(String id) async => switch (await of(id)) {
    final one? when one.whole => one,
    _ => null,
  };

  Future<KeptRecording?> _change(
    String id,
    Json? Function(KeptRecording kept) next,
  ) => _index.update((rows) {
    final at = rows.indexWhere(
      (row) => row['owner'] == owner && row['recording'] == id,
    );
    if (at < 0) return null;
    final kept = KeptRecording(rows[at]);
    final changes = next(kept);
    if (changes == null) return kept;
    final now = kept._with(changes);
    rows[at] = now.data;
    return now;
  });

  Future<void> begin(
    CatalogBook book,
    AudiobookDetails details, {
    required bool metered,
  }) async {
    final id = details.audiobook.id;
    if (await of(id) == null) await files.remove(id);
    await _write(details);
    await _index.update<void>((rows) {
      for (final (i, row) in rows.indexed) {
        if (row['recording'] == id) rows[i] = {...row}..remove('whole');
      }
      rows
        ..removeWhere((row) => row['owner'] == owner && row['recording'] == id)
        ..add(KeptRecording.begin(owner, book, details, metered: metered).data);
    });
  }

  Future<void> _write(AudiobookDetails details) => files.put(
    details.audiobook.id,
    'details',
    utf8.encode(jsonEncode(details.toJson())),
  );

  Future<AudiobookDetails?> _read(String id) async {
    final length = await files.length(id, 'details');
    if (length == 0) return null;
    final raw = utf8.decode(await files.read(id, 'details', 0, length));
    return AudiobookDetails.fromJson(jsonDecode(raw) as Json);
  }

  Future<AudiobookDetails?> written(KeptRecording one) async =>
      switch (await _read(one.id)) {
        final found? when found.version == one.version => found,
        _ => null,
      };

  Future<AudiobookDetails?> details(String id) async {
    final kept = await of(id), found = await _read(id);
    if (kept == null || found == null || found.version != kept.version) {
      return null;
    }
    final Json json = found.toJson(),
        place = switch (kept.place) {
          final here? => {
            'part': here.part,
            'atMs': here.at,
            'revision': kept.revision,
            'savedAt': kept.data['placedAt'] as int? ?? kept.date,
          },
          null => const {},
        };
    final about = {...json['audiobook'] as Json}..remove('place');
    return AudiobookDetails.fromJson({
      ...json,
      'audiobook': {...about, if (place.isNotEmpty) 'place': place},
    });
  }

  Future<void> learn(AudiobookDetails now, {int? began}) async {
    final id = now.audiobook.id, kept = await whole(id);
    if (kept == null) return;
    if (now.version != kept.version) {
      if (!kept.outdated) await _change(id, (_) => {'outdated': true});
      return;
    }
    await _write(now);
    await _change(
      id,
      (kept) => {
        ...KeptRecording._facts(now),
        'outdated': null,
        if (!kept.waiting) ..._at(now.audiobook.place, began),
      },
    );
  }

  Future<void> again(AudiobookDetails now) async {
    final id = now.audiobook.id;
    await files.remove(id);
    await _write(now);
    await _change(
      id,
      (_) => {
        ...KeptRecording._facts(now),
        'whole': null,
        'outdated': null,
        'tags': null,
      },
    );
  }

  Future<void> finish(AudiobookDetails now, {int? began}) async {
    await _write(now);
    await _change(
      now.audiobook.id,
      (kept) => {
        ...KeptRecording._facts(now),
        'whole': true,
        'paused': null,
        'tags': null,
        'savedAt': DateTime.now().millisecondsSinceEpoch ~/ 1000,
        if (!kept.waiting) ..._at(now.audiobook.place, began),
      },
    );
  }

  Future<bool> complete(KeptRecording one) async {
    final now = one.whole ? null : await written(one);
    if (now == null) return false;
    for (final (i, part) in now.parts.indexed) {
      if (await files.length(one.id, '$i') != part.bytes) return false;
    }
    return true;
  }

  Future<double> share(KeptRecording one) async {
    final now = await written(one);
    if (now == null || one.bytes <= 0) return 0;
    var had = 0;
    for (final i in now.parts.indexed.map((part) => part.$1)) {
      had += await files.length(one.id, '$i');
    }
    return (had / one.bytes).clamp(0, 1);
  }

  Future<KeptRecording?> pause(String id) =>
      _change(id, (kept) => kept.whole ? null : {'paused': true});

  Future<KeptRecording?> resume(String id, {required bool metered}) =>
      _change(id, (_) => {'paused': null, if (metered) 'metered': true});

  Future<void> settle() async {
    for (final one in await all()) {
      if (!await complete(one)) continue;
      if (await written(one) case final now?) await finish(now);
    }
  }

  Future<void> allowMetered(String id) => _change(id, (_) => {'metered': true});

  Future<bool> tagged(String id, int part, String? tag) async {
    var same = true;
    await _change(id, (kept) {
      final tags = kept.tags;
      if (tags['$part'] case final String before) {
        same = before == tag;
        return null;
      }
      return tag == null
          ? null
          : {
              'tags': {...tags, '$part': tag},
            };
    });
    return same;
  }

  static Json _which(WhichReading reading) => {
    'placeReading': null,
    'placeBegins': null,
    ...reading.kept,
  };

  static Json _at(AudiobookPlace? place, int? began) => {
    'place': place == null ? null : [place.part, place.atMs],
    'revision': place?.revision,
    'placedAt': place?.savedAt,
    'unsent': null,
    'doubt': null,
    ..._which((known: began, begins: false)),
  };

  Future<void> stay(
    String id,
    RecordedPlace here,
    int revision, [
    WhichReading reading = anyReading,
  ]) => _change(
    id,
    (_) => {
      ..._which(reading),
      'place': [here.part, here.at],
      'revision': revision,
      'placedAt': DateTime.now().millisecondsSinceEpoch ~/ 1000,
      'unsent': true,
    },
  );

  Future<void> doubted(String id, RecordedPlace here) => _change(
    id,
    (kept) => kept.doubt == null
        ? {
            'doubt': [here.part, here.at],
          }
        : null,
  );

  Future<void> sent(String id, AudiobookPlace? there, {int? began}) =>
      _change(id, (_) => _at(there, began));

  Future<Uint8List?> cover(String id) async {
    try {
      final kept = (await all())
          .where((one) => one.id == id || one.data['bookId'] == id)
          .firstOrNull;
      if (kept == null) return null;
      final length = await files.length(kept.id, 'cover');
      return length == 0 ? null : await files.read(kept.id, 'cover', 0, length);
    } on Object catch (_) {
      return null;
    }
  }

  Future<void> leave() async {
    for (final one in await all()) {
      if (!one.waiting) await remove(one.id);
    }
  }

  Future<void> remove(String id) async {
    await _index.update<void>(
      (rows) => rows.removeWhere(
        (row) => row['owner'] == owner && row['recording'] == id,
      ),
    );
    await files.remove(id);
  }

  Future<void> connect() async {
    final gone = await _index.update((rows) {
      final others = [
        for (final row in rows)
          if (row['owner'] != owner && row['unsent'] != true) row,
      ];
      others.forEach(rows.remove);
      return others;
    });
    for (final row in gone) {
      await files.remove(row['recording'] as String);
    }
  }
}
