import 'dart:convert';
import 'dart:typed_data';

import 'package:crypto/crypto.dart';

import '../api.dart';
import '../api/models.g.dart' as wire;
import '../asked_place.dart';
import '../catalog.dart';
import '../progress.dart';
import '../which_reading.dart';
import 'book_files.dart';
import 'kept_item.dart';

const coverPath = 'cover:';

String pictureFile(String book, String path) {
  final digest = sha256.convert(utf8.encode(path)).toString();
  return 'page-$book-i${digest.substring(0, 24)}';
}

Set<String> picturePaths(Iterable<Json> marks) => {
  for (final mark in marks)
    if (mark['kind'] == 'figure')
      if (mark['image'] case final String path when path.isNotEmpty) path,
};

List<Object?> chapterNames(Json? detail) => [
  for (final section in (detail?['sections'] as List? ?? const []).cast<Json>())
    [
      section['href'],
      section['chapter'],
      section['title'],
      section['opening'],
      section['picture'],
    ],
  detail?['contents'] ?? const [],
  detail?['printedChapters'] ?? const [],
];

bool namesChapters(Json? detail) => [
  ...?detail?['contents'] as List?,
  ...?detail?['printedChapters'] as List?,
].isNotEmpty;

bool beginsSections(Json? detail) => (detail?['sections'] as List? ?? const [])
    .cast<Json>()
    .any((section) => section['opening'] != null || section['picture'] == true);

class SavedEntry implements KeptItem {
  SavedEntry(this.data);
  final Json data;
  @override
  String get id => data['bookId'] as String;
  String get edition => data['editionId'] as String;
  @override
  bool get automatic => data['automatic'] == true;
  @override
  bool get waiting => data['placeUnsent'] == true;
  bool get unnamed => waiting && data['placeUnnamed'] == true;
  int get pages => data['pages'] as int? ?? 0;
  bool get listsPictures => data['listsPictures'] == true;
  Map<String, int?> get pictures =>
      (data['pictures'] as Json?)?.cast<String, int?>() ?? const {};
  Iterable<String> get missing =>
      pictures.entries.where((e) => e.value == null).map((e) => e.key);
  bool get listed => listsPictures && pictures.containsKey(coverPath);
  bool get lacksPictures => pages == 0 && (!listed || missing.isNotEmpty);
  @override
  int get bytes =>
      (data['bytes'] as int) +
      pictures.values.fold(0, (sum, size) => sum + (size ?? 0));
  @override
  int get date => data['savedAt'] as int;
  @override
  CatalogBook get book =>
      CatalogBook.fromJson({...data, 'id': id, 'library': ''});
}

class SavedCopy {
  SavedCopy(this.data, this.files, {this.unnamed = false});
  final Json data;
  final BookFiles files;
  final bool unnamed;
  String get id => data['bookId'] as String;
  String get edition => data['editionId'] as String;
  Json get manifest => data['manifest'] as Json;
  Checkpoint? get place => data['place'] == null
      ? null
      : checkpoint(wire.Checkpoint.fromJson(data['place'] as Json));
  bool get waiting => data['placeUnsent'] == true && place != null;
  WhichReading get reading => readingIn(data);
  AskedPlace? get asked => waiting && !unnamed ? askedIn(data) : null;
  bool isEarlier(int? began) =>
      waiting && reading.isOver(began, revision: place!.revision);
  Json? get layout => data['pages'] as Json?;
  List<String> get order => {
    for (final part
        in ((layout?['pages'] ?? manifest['blocks']) as List? ?? const [])
            .cast<Json>())
      part['href'] as String,
  }.toList();
  String? text(String id) => (data['texts'] as Json)[id] as String?;
  List<Json> marks(String href) =>
      (((data['markup'] as Json?)?[href] as List?) ?? const []).cast<Json>();
  Future<Uint8List> image(int index) async {
    try {
      final encoded = await files.read('page-$id-${index + 1}');
      if (encoded != null && encoded.isNotEmpty) return base64Decode(encoded);
    } on Object catch (_) {}
    throw const ApiFailure(0, 'not_saved');
  }

  Future<Uint8List?> picture(String path) async {
    try {
      final encoded = await files.read(pictureFile(id, path));
      if (encoded != null && encoded.isNotEmpty) return base64Decode(encoded);
    } on Object catch (_) {}
    return null;
  }

  int? expectedRevision(Checkpoint? remote) {
    if (remote == null) return 0;
    if (reading.begins) return remote.revision;
    if (!unnamed && remote.revision == place!.revision) return remote.revision;
    return beyond(remote) ? remote.revision : null;
  }

  bool beyond(Checkpoint remote) {
    final local = place!;
    int order(Checkpoint point) {
      final pages = layout;
      if (pages != null) {
        return (pages['pages'] as List).cast<Json>().indexWhere(
          (p) => p['href'] == point.href,
        );
      }
      final blocks = (manifest['blocks'] as List).cast<Json>();
      bool earlier(Json b) =>
          b['href'] == point.href && (b['start'] as int) <= point.offset;
      final inside = blocks.indexWhere(
        (b) => earlier(b) && point.offset < (b['end'] as int),
      );
      if (inside >= 0) return inside;
      final last = blocks.lastIndexWhere(earlier);
      return last >= 0
          ? last
          : blocks.indexWhere((b) => b['href'] == point.href);
    }

    final a = order(local), b = order(remote);
    return a > b || a == b && local.offset > remote.offset;
  }
}
