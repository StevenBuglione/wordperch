import 'dart:convert';
import 'dart:typed_data';

import 'package:crypto/crypto.dart';

import 'api.dart';
import 'api/calls.g.dart';
import 'offline/saved_copy.dart';
import 'progress.dart';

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

Checkpoint? _elsewhere(Json copy) => switch (copy['placeElsewhere']) {
  {'href': final String href, 'offset': final int offset} => (
    href: href,
    offset: offset,
    revision: 0,
    device: null,
    at: null,
  ),
  _ => null,
};

class Edition {
  Edition.fromJson(Json copy, Json manifest)
    : manifest = manifest,
      id = copy['editionId'] as String,
      title = copy['title'] as String,
      layout = copy['layout'] as String?,
      placeNotice = copy['placeNotice'] as String?,
      placeElsewhere = _elsewhere(copy) {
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
  Edition.display(Json data)
    : manifest = null,
      id = data['editionId'] as String,
      title = data['title'] as String,
      layout = data['layout'] as String?,
      placeNotice = data['placeNotice'] as String?,
      placeElsewhere = _elsewhere(data) {
    chapters = List.unmodifiable(
      (data['sections'] as List).cast<Json>().map((s) => s['href'] as String),
    );
    for (final s in (data['sections'] as List).cast<Json>()) {
      final length = s['length'];
      if (length is int && length >= 0) {
        _displayLengths[s['href'] as String] = length;
      }
    }
    final section = data['href'] as String;
    if (!chapters.contains(section)) {
      throw const ApiFailure(409, 'edition_changed');
    }
    opening = (href: section, text: _verified(data, section));
  }
  ({String href, String text})? opening;
  final Json? manifest;
  final String id, title;
  final String? layout, placeNotice;
  final Checkpoint? placeElsewhere;
  final _sections = <String, List<Block>>{};
  final _displayLengths = <String, int>{};
  int? lengthOf(String href) =>
      _sections[href]?.last.end ?? _displayLengths[href];
  late final List<String> chapters;
  List<Block> blocks(String href) => List.unmodifiable(_sections[href]!);
}

class Editions {
  const Editions(this.api, {this.saved});
  final SavedCopy? saved;
  final Api api;

  Future<Edition> prepare(String id, {bool opening = true}) async {
    final cached = saved;
    if (cached != null) {
      if (id != cached.id) throw const ApiFailure(0, 'not_saved');
      return Edition.fromJson({
        ...cached.manifest,
        ...cached.data,
      }, cached.manifest);
    }
    if (api.isDisplay) {
      return Edition.display(
        await api.get(Operation.postDisplayBooksIdOpen, path: {'id': id}),
      );
    }
    final copy = await api.get(
      Operation.prepareBook,
      path: {'id': id},
      query: {if (!opening) 'opening': 'false'},
    );
    final manifest = await api.get(
      Operation.readingManifest,
      path: {'edition': copy['editionId'] as String},
    );
    return Edition.fromJson(copy, manifest);
  }

  Future<String> block(String edition, Block descriptor) async {
    final cached = saved;
    if (cached != null) {
      final text = cached.text(descriptor.id);
      if (cached.edition != edition || text == null) {
        throw const ApiFailure(0, 'not_saved');
      }
      return checkedBlock(text, descriptor);
    }
    final payload = await ApiCalls(
      api,
    ).readBlock(edition: edition, id: descriptor.id);
    final served = payload.descriptor;
    if ((
          id: served.id,
          href: served.href,
          spine: served.spineIndex,
          start: served.start,
          end: served.end,
          digest: served.sha256,
        ) !=
        descriptor) {
      throw const ApiFailure(409, 'block_changed');
    }
    return checkedBlock(payload.text, descriptor);
  }

  static String checkedBlock(String text, Block descriptor) {
    if (text.length != descriptor.end - descriptor.start ||
        sha256.convert(utf8.encode(text)).toString() != descriptor.digest) {
      throw const ApiFailure(409, 'block_changed');
    }
    return text;
  }

  Future<String> textAt(String edition, String href) async {
    if (api.isDisplay) {
      return _verified(
        await api.get(
          Operation.getDisplayEditionsEditionSection,
          path: {'edition': edition},
          query: {'href': href},
        ),
        href,
      );
    }
    final manifest = await api.get(
      Operation.readingManifest,
      path: {'edition': edition},
    );
    return chapter(
      Edition.fromJson({'title': '', ...manifest}, manifest),
      href,
    );
  }

  Future<String> chapter(Edition edition, String href) async {
    if (api.isDisplay) {
      final saved = edition.opening;
      if (saved != null && saved.href == href) return saved.text;
      return _verified(
        await api.get(
          Operation.getDisplayEditionsEditionSection,
          path: {'edition': edition.id},
          query: {'href': href},
        ),
        href,
      );
    }
    final result = StringBuffer();
    for (final part in edition.blocks(href)) {
      result.write(await block(edition.id, part));
    }
    return result.toString();
  }

  Future<Uint8List> illustration(
    String edition,
    String path, {
    int? width,
  }) async =>
      await saved?.picture(path) ??
      (await api.call(
        Operation.readerBookImage,
        path: {'edition': edition},
        query: {'path': path, 'width': ?width?.toString()},
      )).bytes;

  Future<List<Json>> markup(String edition, String href) async {
    if (saved != null) return saved!.marks(href);
    final data = await api.get(
      Operation.readerChapterMarkup,
      path: {'edition': edition},
      query: {'href': href},
    );
    if (data['href'] != href) throw const ApiFailure(409, 'edition_changed');
    return (data['marks'] as List? ?? const []).cast<Json>();
  }
}

String _verified(Json data, String href) {
  final text = data['text'] as String;
  if (data['href'] != href ||
      data['sha256'] != sha256.convert(utf8.encode(text)).toString()) {
    throw const ApiFailure(409, 'section_changed');
  }
  return text;
}
