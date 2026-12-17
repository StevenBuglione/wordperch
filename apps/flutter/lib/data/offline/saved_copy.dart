import 'dart:convert';
import 'dart:typed_data';
import '../api.dart';
import '../catalog.dart';
import '../progress.dart';
import 'book_files.dart';
import '../api/models.g.dart' as wire;

class SavedEntry {
  SavedEntry(this.data);
  final Json data;
  String get id => data['bookId'] as String;
  String get edition => data['editionId'] as String;
  bool get automatic => data['automatic'] == true;
  bool get waiting => data['placeUnsent'] == true;
  int get pages => data['pages'] as int? ?? 0;
  int get bytes => data['bytes'] as int;
  int get date => data['savedAt'] as int;
  CatalogBook get book =>
      CatalogBook.fromJson({...data, 'id': id, 'library': ''});
}

class SavedCopy {
  SavedCopy(this.data, this.files);
  final Json data;
  final BookFiles files;
  String get id => data['bookId'] as String;
  String get edition => data['editionId'] as String;
  Json get manifest => data['manifest'] as Json;
  Checkpoint? get place => data['place'] == null
      ? null
      : checkpoint(wire.Checkpoint.fromJson(data['place'] as Json));
  bool get waiting => data['placeUnsent'] == true && place != null;
  Json? get layout => data['pages'] as Json?;
  String? text(String id) => (data['texts'] as Json)[id] as String?;
  List<Json> marks(String href) =>
      (((data['markup'] as Json?)?[href] as List?) ?? const []).cast<Json>();
  Future<Uint8List> image(int index) async {
    try {
      final encoded = await files.read('page-$id-${index + 1}');
      if (encoded != null && encoded.isNotEmpty) return base64Decode(encoded);
    } catch (_) {
      /* A missing or damaged page is not a request to open the network. */
    }
    throw const ApiFailure(0, 'not_saved');
  }

  // Revisions win for explicit seeks. After a move on another device,
  // compare actual positions in the issue or manifest, never href strings.
  int? expectedRevision(Checkpoint? remote) {
    final local = place!;
    if (remote == null) return 0;
    if (remote.revision == local.revision) return remote.revision;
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
    return (a > b || a == b && local.offset > remote.offset)
        ? remote.revision
        : null;
  }
}
