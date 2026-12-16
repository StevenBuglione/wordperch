import 'dart:convert';
import 'package:crypto/crypto.dart';
import 'api.dart';

typedef Block = ({
  String id,
  String href,
  int spine,
  int start,
  int end,
  String digest,
});
Block _block(Json v) => (
  id: v['id'] as String,
  href: v['href'] as String,
  spine: v['spineIndex'] as int,
  start: v['start'] as int,
  end: v['end'] as int,
  digest: v['sha256'] as String,
);

class Edition {
  Edition.fromJson(Json copy, Json manifest)
    : id = copy['editionId'] as String,
      title = copy['title'] as String,
      layout = copy['layout'] as String?,
      placeNotice = copy['placeNotice'] as String? {
    for (final key in ['editionId', 'sourceSha256', 'textVersion']) {
      if (copy[key] == null || copy[key] != manifest[key]) {
        throw const ApiFailure(409, 'edition_changed');
      }
    }
    for (final entry in (manifest['blocks'] as List).cast<Json>()) {
      final block = _block(entry);
      _sections.putIfAbsent(block.href, () => []).add(block);
    }
    for (final section in _sections.values) {
      section.sort((a, b) => a.start.compareTo(b.start));
      var at = 0;
      for (final block in section) {
        if (block.start != at ||
            block.end < at ||
            block.spine != section.first.spine) {
          throw const ApiFailure(502, 'invalid_manifest');
        }
        at = block.end;
      }
    }
    chapters = List.unmodifiable(
      _sections.keys.toList()..sort(
        (a, b) =>
            _sections[a]!.first.spine.compareTo(_sections[b]!.first.spine),
      ),
    );
  }
  final String id, title;
  final String? layout, placeNotice;
  final _sections = <String, List<Block>>{};
  late final List<String> chapters;
  List<Block> blocks(String href) => List.unmodifiable(_sections[href]!);
}

class Editions {
  const Editions(this.api);
  final Api api;

  Future<Edition> prepare(String id) async {
    final copy = await api.get(Operation.prepareBook, path: {'id': id});
    final manifest = await api.get(
      Operation.readingManifest,
      path: {'edition': copy['editionId'] as String},
    );
    return Edition.fromJson(copy, manifest);
  }

  Future<String> block(String edition, Block descriptor) async {
    final payload = await api.get(
      Operation.readBlock,
      path: {'edition': edition, 'id': descriptor.id},
    );
    final text = payload['text'] as String;
    if (_block(payload['descriptor'] as Json) != descriptor ||
        text.length != descriptor.end - descriptor.start ||
        sha256.convert(utf8.encode(text)).toString() != descriptor.digest) {
      throw const ApiFailure(409, 'block_changed');
    }
    return text;
  }

  Future<String> chapter(Edition edition, String href) async {
    final result = StringBuffer();
    for (final part in edition.blocks(href)) {
      result.write(await block(edition.id, part));
    }
    return result.toString();
  }

  Future<List<Json>> markup(String edition, String href) async {
    final data = await api.get(
      Operation.readerChapterMarkup,
      path: {'edition': edition},
      query: {'href': href},
    );
    return (data['marks'] as List? ?? const []).cast<Json>();
  }
}
