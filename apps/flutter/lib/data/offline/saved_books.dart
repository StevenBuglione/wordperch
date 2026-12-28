import 'dart:convert';
import 'dart:math';
import 'dart:typed_data';

import '../api.dart';
import '../asked_place.dart';
import '../progress.dart';
import '../which_reading.dart';
import 'book_files.dart';
import 'left_places.dart';
import 'saved_copy.dart';
import 'storage.dart';

const _index = 'saved.books',
    _listed = 'saved.placesListed',
    _whose = 'saved.reader',
    _dropped = 'saved.dropped',
    _reader = 'notes.lastReader';

Future<String?> lastReader(QueueStore store, Uri server) async {
  final prefix = ownerKey(server, '', display: false);
  String? value;
  await store.access([_reader], (bucket) => value = bucket[_reader]);
  return value?.startsWith(prefix) == true && value!.length > prefix.length
      ? value!.substring(prefix.length)
      : null;
}

class SavedBooks {
  SavedBooks(this.store, this.files, this.owner);
  final QueueStore store;
  final BookFiles files;
  final String owner;
  bool _mine(Bucket b) => b[_reader] == owner && (b[_whose] ?? owner) == owner;
  void _check(Bucket b) {
    if (!_mine(b)) throw const StorageFailure();
  }

  List<SavedEntry> _decode(String? source) {
    final entries = (jsonDecode(source ?? '[]') as List)
        .cast<Json>()
        .map(SavedEntry.new)
        .toList();
    final seen = <String>{};
    for (final e in entries) {
      fileName('book-${e.id}');
      if (!seen.add(e.id) ||
          e.edition.isEmpty ||
          e.bytes < 0 ||
          e.date < 0 ||
          e.pages < 0 ||
          e.book.title.isEmpty) {
        throw const StorageFailure();
      }
    }
    return entries;
  }

  List<SavedEntry> _dropUnnamed(Bucket bucket) {
    if (bucket[_whose] != null || bucket[_listed] == null) return const [];
    final entries = _decode(bucket[_index]);
    if (entries.isEmpty) return const [];
    final unnamed = entries.where((e) => !e.waiting).toList();
    if (unnamed.isNotEmpty && bucket[_reader] == owner) bucket[_dropped] = '1';
    entries.removeWhere(unnamed.contains);
    bucket[_index] = entries.isEmpty
        ? null
        : jsonEncode([
            for (final entry in entries) {...entry.data, 'placeUnnamed': true},
          ]);
    return unnamed;
  }

  Future<void>? _connecting;

  Future<bool> connect() {
    final connecting = _connect();
    _connecting = connecting.then((_) {}, onError: (Object _) {});
    return connecting;
  }

  Future<bool> _connect() async {
    var restored = false;
    await store.sendInTurn('books', () async {
      await _setAsideUnsent();
      var left = const <SavedEntry>[];
      await store.access(
        [...searchKeys, _reader, _index, _listed, _whose, _dropped],
        (bucket) {
          left = _dropUnnamed(bucket);
          final whose = bucket[_whose] ?? bucket[_reader];
          restored = whose == owner;
          if (!restored) bucket[_dropped] = null;
          final entries = _decode(bucket[_index]);
          if (bucket[_reader] != owner) forgetSearches(bucket);
          bucket[_reader] = owner;
          if (!restored && entries.isNotEmpty) {
            if (whose != null &&
                (bucket[_listed] == null || entries.any((e) => e.waiting))) {
              bucket[_whose] = whose;
              return;
            }
            left = [...left, ...entries];
            bucket[_index] = null;
          }
          if (bucket[_index] == null) bucket[_listed] = '1';
          bucket[_whose] = owner;
        },
      );
      await _discard(left);
    });
    return restored;
  }

  Future<void> leave() => store.sendInTurn('books', () async {
    await _setAsideUnsent(leaving: true);
    var gone = const <SavedEntry>[];
    await store.access([_index, _listed, _whose, _reader], (bucket) {
      final whose = bucket[_whose] ?? bucket[_reader];
      if (whose != owner || bucket[_listed] == null) return;
      final entries = _decode(bucket[_index]);
      gone = entries.where((e) => !e.waiting).toList();
      entries.removeWhere(gone.contains);
      bucket[_index] = entries.isEmpty
          ? null
          : jsonEncode([for (final entry in entries) entry.data]);
    });
    await _discard(gone);
  });

  Future<void> _setAsideUnsent({bool leaving = false}) async {
    String? index, whose;
    var listed = false;
    await store.access([_reader, _index, _listed, _whose], (bucket) {
      index = bucket[_index];
      listed = bucket[_listed] != null;
      whose = bucket[_whose] ?? (leaving || !listed ? bucket[_reader] : null);
    });
    final last = whose;
    if (index == null || last == null || (last == owner) != leaving) return;
    final copies = <SavedCopy>[];
    final List<SavedEntry> entries;
    try {
      entries = _decode(index);
    } on Object catch (_) {
      return;
    }
    for (final entry in entries) {
      if (entry.unnamed) return;
      try {
        final copy = await _read(entry);
        if (copy != null && copy.waiting) copies.add(copy);
      } on Object catch (_) {
        if (entry.waiting || !listed) return;
      }
    }
    final places = LeftPlaces.keyFor(last);
    await store.access([_index, _listed, places], (bucket) {
      if (bucket[_index] != index) return;
      bucket[places] = LeftPlaces.adding(bucket[places], copies);
      bucket[_index] = jsonEncode([
        for (final entry in _decode(index))
          {...entry.data}..remove('placeUnsent'),
      ]);
      bucket[_listed] = '1';
    });
  }

  Future<T> _run<T>(Future<T> Function(List<SavedEntry> entries) work) async {
    await _connecting;
    late T result;
    await store.sendInTurn('books', () async {
      String? raw;
      var migrate = false;
      var unnamed = const <SavedEntry>[];
      await store.access([_reader, _index, _listed, _whose, _dropped], (
        bucket,
      ) {
        _check(bucket);
        unnamed = _dropUnnamed(bucket);
        bucket[_whose] = owner;
        raw = bucket[_index];
        migrate = bucket[_listed] == null;
      });
      await _discard(unnamed);
      final entries = _decode(raw);
      if (migrate && entries.isNotEmpty) {
        for (var i = 0; i < entries.length; i++) {
          final entry = entries[i];
          final copy = await _read(entry);
          if (copy?.waiting == true && !entry.waiting) {
            entries[i] = SavedEntry({...entry.data, 'placeUnsent': true});
          }
        }
        await _publish(entries, listed: true);
      }
      result = await work(entries);
    });
    return result;
  }

  Future<void> _publish(List<SavedEntry> entries, {bool listed = false}) =>
      store.access([_reader, _index, _whose, if (listed) _listed], (bucket) {
        _check(bucket);
        bucket[_index] = jsonEncode([for (final entry in entries) entry.data]);
        if (listed) bucket[_listed] = '1';
      });
  Future<List<SavedEntry>> list() => _run(
    (entries) async => entries..sort((a, b) => b.date.compareTo(a.date)),
  );
  Future<SavedCopy?> open(String id) =>
      _run((entries) => _read(entries.where((e) => e.id == id).firstOrNull));
  Future<SavedCopy?> _read(SavedEntry? entry) async {
    if (entry == null) return null;
    final source = await files.read('book-${entry.id}');
    if (source == null) return null;
    final copy = SavedCopy(
      jsonDecode(source) as Json,
      files,
      unnamed: entry.unnamed,
    );
    if (copy.id != entry.id ||
        copy.edition != entry.edition ||
        copy.manifest['editionId'] != entry.edition) {
      throw const StorageFailure();
    }
    return copy;
  }

  Future<void> _replace(
    String id,
    String value,
    List<SavedEntry> entries,
  ) async {
    final path = 'book-$id';
    final old = await files.read(path);
    await files.put(path, value);
    try {
      await _publish(entries);
    } on Object catch (_) {
      if (old != null) {
        await files.put(path, old);
      } else {
        await files.remove(path);
      }
      rethrow;
    }
  }

  Future<bool> place(
    String id,
    String edition,
    Checkpoint value, {
    required bool waiting,
    bool unnamed = false,
    Checkpoint? replacing,
    WhichReading reading = anyReading,
    WhichReading? instead,
    AskedPlace? asked,
  }) => _run((entries) async {
    final index = entries.indexWhere((e) => e.id == id && e.edition == edition);
    if (index < 0) return false;
    final copy = await _read(entries[index]);
    if (copy == null ||
        replacing != null &&
            (!copy.waiting ||
                copy.place != replacing ||
                instead != null && copy.reading != instead)) {
      return false;
    }
    if (replacing == null &&
        copy.waiting &&
        !copy.unnamed &&
        copy.place!.revision > value.revision) {
      return false;
    }
    final source = jsonEncode({
      ...{...copy.data}
        ..remove('placeNotice')
        ..remove('placeReading')
        ..remove('placeBegins')
        ..remove('placeAsked'),
      'place': encodePlace(value),
      'placeUnsent': waiting,
      ...reading.kept,
      if (waiting) ...keptAsked(asked),
    });
    entries[index] = SavedEntry({
      ...entries[index].data,
      'placeUnsent': waiting,
      'placeUnnamed': waiting && unnamed,
    });
    await _replace(id, source, entries);
    return true;
  });

  Future<bool> renameChapters(String id, String edition, Json detail) => _run((
    entries,
  ) async {
    final index = entries.indexWhere((e) => e.id == id && e.edition == edition);
    if (index < 0) return false;
    final copy = await _read(entries[index]);
    final before = copy?.data['detail'] as Json?;
    if (copy == null ||
        namesChapters(before) && !namesChapters(detail) ||
        beginsSections(before) &&
            !beginsSections(detail) &&
            !namesChapters(detail) ||
        jsonEncode(chapterNames(before)) == jsonEncode(chapterNames(detail))) {
      return false;
    }
    final source = jsonEncode({...copy.data, 'detail': detail});
    final grown = source.length - jsonEncode(copy.data).length;
    entries[index] = SavedEntry({
      ...entries[index].data,
      'bytes': max(0, (entries[index].data['bytes'] as int) + grown),
    });
    await _replace(id, source, entries);
    return true;
  });

  Future<bool> keep(
    Json data, {
    bool automatic = false,
    bool listed = false,
    Future<int> Function()? pages,
    bool Function()? current,
  }) => _run((entries) async {
    if (current != null && !current()) return false;
    final id = data['bookId'] as String;
    final old = entries.where((e) => e.id == id).firstOrNull;
    if (old != null && (!old.automatic || old.waiting)) return false;
    if (automatic && entries.any((e) => e.automatic && e.waiting)) return false;
    if (automatic && old != null && old.edition == data['editionId']) {
      final previous = await _read(old);
      final revision = (data['place'] as Json?)?['revision'] as int?;
      if ((previous?.place?.revision ?? 0) > (revision ?? 0)) return false;
    }
    if (current != null && !current()) return false;
    final replaced = entries
        .where((e) => e.id != id && automatic && e.automatic)
        .toList();
    entries.removeWhere((e) => e.id == id || replaced.contains(e));
    final source = jsonEncode(data);
    final count = ((data['pages'] as Json?)?['pages'] as List?)?.length ?? 0;
    final before = old != null && old.edition == data['editionId']
        ? old.pictures
        : const <String, int?>{};
    final wanted = {
      for (final marks in ((data['markup'] as Json?) ?? const {}).values)
        ...picturePaths((marks as List).cast<Json>()),
      if (count == 0) coverPath,
    };
    try {
      final size = source.length + (await pages?.call() ?? 0);
      entries.add(
        SavedEntry({
          for (final key in [
            'bookId',
            'title',
            'author',
            'editionId',
            'savedAt',
          ])
            if (data[key] != null) key: data[key],
          'bytes': size,
          if (count > 0) 'pages': count,
          if (wanted.isNotEmpty)
            'pictures': {for (final path in wanted) path: before[path]},
          if (listed) 'listsPictures': true,
          if (automatic) 'automatic': true,
          if (data['placeUnsent'] == true) 'placeUnsent': true,
        }),
      );
      await _replace(id, source, entries);
    } on Object catch (_) {
      await _removePages(id, count);
      rethrow;
    }
    if (old != null) {
      await _removePictures(
        id,
        old.pictures.keys.where(
          (path) => !wanted.contains(path) || before[path] == null,
        ),
      );
    }
    for (final item in replaced) {
      await files.remove('book-${item.id}');
      await _removePictures(item.id, item.pictures.keys);
    }
    return true;
  });

  Future<void> _removePages(String id, int count) async {
    for (var i = 1; i <= count; i++) {
      await files.remove('page-$id-$i');
    }
  }

  Future<void> _removePictures(String id, Iterable<String> paths) async {
    for (final path in paths) {
      await files.remove(pictureFile(id, path));
    }
  }

  Future<void> _removeFiles(SavedEntry entry) async {
    await files.remove('book-${entry.id}');
    await _removePages(entry.id, entry.pages);
    await _removePictures(entry.id, entry.pictures.keys);
  }

  Future<Uint8List?> cover(String id) async {
    try {
      final entry = (await list()).where((e) => e.id == id).firstOrNull;
      if (entry == null) return null;
      final file = entry.pages > 0 ? 'page-$id-1' : pictureFile(id, coverPath);
      final encoded = await files.read(file);
      if (encoded != null && encoded.isNotEmpty) return base64Decode(encoded);
    } on Object catch (_) {}
    return null;
  }

  Future<SavedEntry?> listPictures(
    String id,
    String edition,
    Map<String, List<Json>> marks,
  ) => _run((entries) async {
    final index = entries.indexWhere((e) => e.id == id && e.edition == edition);
    if (index < 0) return null;
    final copy = await _read(entries[index]);
    if (copy == null) return null;
    final markup = {...?copy.data['markup'] as Json?, ...marks};
    final before = entries[index].pictures;
    final entry = SavedEntry({
      ...entries[index].data,
      'pictures': {
        for (final chapter in markup.values)
          for (final path in picturePaths((chapter as List).cast<Json>()))
            path: before[path],
        coverPath: before[coverPath],
      },
      'listsPictures': true,
    });
    entries[index] = entry;
    await _replace(id, jsonEncode({...copy.data, 'markup': markup}), entries);
    await _removePictures(
      id,
      before.keys.where((path) => !entry.pictures.containsKey(path)),
    );
    return entry;
  });

  Future<SavedEntry?> keepPicture(
    String id,
    String edition,
    String path,
    String contents,
  ) => _run((entries) async {
    final index = entries.indexWhere((e) => e.id == id && e.edition == edition);
    if (index < 0 || !entries[index].pictures.containsKey(path)) return null;
    final entry = SavedEntry({
      ...entries[index].data,
      'pictures': {...entries[index].pictures, path: contents.length},
    });
    entries[index] = entry;
    final file = pictureFile(id, path);
    try {
      if (contents.isNotEmpty) await files.put(file, contents);
      await _publish(entries);
    } on Object catch (_) {
      await files.remove(file);
      rethrow;
    }
    return entry;
  });

  Future<int> remove([String? id]) => _run((entries) async {
    final targets = entries.where((e) => id == null || e.id == id).toList();
    final removable = targets.where((e) => !e.waiting).toList();
    if (removable.isEmpty) return targets.length;
    entries.removeWhere(removable.contains);
    await _publish(entries);
    for (final e in removable) {
      await _removeFiles(e);
    }
    return targets.length - removable.length;
  });

  Future<void> drop(String id) => _run((entries) async {
    final gone = entries.where((e) => e.id == id).toList();
    if (gone.isEmpty) return;
    entries.removeWhere(gone.contains);
    await _publish(entries);
    await _discard(gone);
  });

  Future<bool> takeDropped() async {
    var dropped = false;
    await store.access([_reader, _whose, _dropped], (bucket) {
      if (!_mine(bucket)) return;
      dropped = bucket[_dropped] != null;
      bucket[_dropped] = null;
    });
    return dropped;
  }

  Future<void> _discard(List<SavedEntry> gone) async {
    for (final entry in gone) {
      await _removeFiles(entry);
    }
  }
}
