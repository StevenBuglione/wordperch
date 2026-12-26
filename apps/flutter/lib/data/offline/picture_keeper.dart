import 'dart:convert';

import '../api.dart';
import '../catalog.dart';
import '../edition.dart';
import 'saved_books.dart';
import 'saved_copy.dart';

const _widths = [480, 720, 1080, 1440, 2160];

int pictureWidth(double pixels) =>
    _widths.where((width) => width >= pixels).firstOrNull ?? _widths.last;

class PictureKeeper {
  PictureKeeper(this.books, this.api);
  final SavedBooks books;
  final Api api;
  final _busy = <String>{};

  Future<void> fill(
    String id,
    String edition,
    int width,
    Future<bool> Function() going, {
    int workers = 1,
    void Function(double value)? progress,
  }) async {
    if (!_busy.add(id)) return;
    try {
      final entry = await _listed(id, edition, going);
      if (entry == null) return;
      await _fetch(entry, width, going, workers, progress);
    } on Object catch (_) {
    } finally {
      _busy.remove(id);
    }
  }

  Future<SavedEntry?> _listed(
    String id,
    String edition,
    Future<bool> Function() going,
  ) async {
    final entry = (await books.list())
        .where((e) => e.id == id && e.edition == edition && e.pages == 0)
        .firstOrNull;
    if (entry == null || entry.listed) return entry;
    final copy = await books.open(id);
    if (copy == null || copy.edition != edition) return null;
    final whole = Edition.fromJson({
      'title': '',
      ...copy.manifest,
    }, copy.manifest);
    final marks = <String, List<Json>>{};
    for (final href in whole.chapters) {
      if (whole.blocks(href).any((b) => copy.text(b.id) == null)) continue;
      if (!await going()) return null;
      marks[href] = await _prepared(
        id,
        edition,
        () => Editions(api).markup(edition, href),
      );
    }
    return books.listPictures(id, edition, marks);
  }

  Future<void> _fetch(
    SavedEntry entry,
    int width,
    Future<bool> Function() going,
    int workers,
    void Function(double value)? progress,
  ) async {
    final left = entry.missing.toList();
    final count = left.length;
    var done = 0, stopped = false;
    Future<void> worker() async {
      while (left.isNotEmpty && !stopped) {
        if (!await going() || left.isEmpty) return;
        final path = left.removeAt(0);
        try {
          final contents = await _picture(entry, path, width);
          if (contents != null &&
              await books.keepPicture(
                    entry.id,
                    entry.edition,
                    path,
                    contents,
                  ) ==
                  null) {
            stopped = true;
          }
        } on ApiFailure catch (e) {
          stopped = e.status < 500;
        }
        progress?.call(++done / count);
      }
    }

    await Future.wait(List.generate(workers, (_) => worker()));
  }

  Future<String?> _picture(SavedEntry entry, String path, int width) async {
    if (path == coverPath) {
      final cover = await Catalog(api).cover(entry.id, size: 'medium');
      return base64Encode(cover ?? const []);
    }
    try {
      final bytes = await _prepared(
        entry.id,
        entry.edition,
        () => Editions(api).illustration(entry.edition, path, width: width),
      );
      return bytes.isEmpty ? null : base64Encode(bytes);
    } on ApiFailure catch (e) {
      if (e.code == 'image_not_found') return '';
      rethrow;
    }
  }

  Future<T> _prepared<T>(
    String id,
    String edition,
    Future<T> Function() ask,
  ) async {
    try {
      return await ask();
    } on ApiFailure catch (e) {
      if (e.code != 'edition_requires_prepare') rethrow;
      final fresh = await Editions(api).prepare(id, opening: false);
      if (fresh.id != edition) rethrow;
      return ask();
    }
  }
}
