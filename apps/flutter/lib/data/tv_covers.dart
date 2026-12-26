import 'dart:async';
import 'dart:typed_data';

import 'api.dart';
import 'catalog.dart';
import 'offline/kept_covers.dart';

const _closedToThisTv = {403, 404, 410};

class TvCovers {
  const TvCovers(this.catalog, this.kept);
  final Catalog catalog;
  final KeptCovers? kept;

  Future<Uint8List?> cover(String book, {String size = 'medium'}) async {
    final before = await kept?.read(book, size);
    try {
      final (:reply, :tag) = await catalog.sizedCover(
        book,
        size,
        known: before?.tag,
      );
      switch (reply.status) {
        case 304:
          return before?.bytes;
        case 404:
          if (before != null) await kept?.drop(book, size);
          return null;
      }
      if (tag != null && reply.bytes.isNotEmpty) {
        unawaited(kept?.keep(book, size, (tag: tag, bytes: reply.bytes)));
      }
      return reply.bytes;
    } on ApiFailure catch (failure) {
      if (before != null && _closedToThisTv.contains(failure.status)) {
        await kept?.drop(book, size);
      }
      rethrow;
    }
  }

  void close() => kept?.close();
}
