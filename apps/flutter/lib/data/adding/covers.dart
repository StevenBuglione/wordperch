import 'dart:typed_data';

import '../../domain/own_cover.dart';
import '../api.dart';
import '../api/calls.g.dart';
import '../api/models.g.dart';

class BookCovers {
  BookCovers(Api api) : _calls = ApiCalls(api);
  final ApiCalls _calls;

  Future<OwnCover?> read(String book) async =>
      switch ((await _calls.readerBookDetail(id: book)).ownCover) {
        final own? => ownCoverOf(own),
        null => null,
      };

  Future<OwnCover> choose(String book, Uint8List picture) async =>
      ownCoverOf(await _calls.chooseOwnCover(id: book, bytes: picture));

  Future<OwnCover> chooseDrawn(String book) async =>
      ownCoverOf(await _calls.chooseDrawnCover(id: book));

  Future<OwnCover> takeBack(String book) async =>
      ownCoverOf(await _calls.takeBackOwnCover(id: book));

  Future<Uint8List?> found(String book) async {
    try {
      final reply = await _calls.bookCover(id: book, of: 'found');
      return reply.bytes.isEmpty ? null : reply.bytes;
    } on ApiFailure catch (failure) {
      if (failure.status == 404) return null;
      rethrow;
    }
  }
}

OwnCover ownCoverOf(BookOwnCover own) => OwnCover(
  version: own.version,
  drawn: own.drawn ?? false,
  yours: own.you ?? false,
  editable: own.editable,
  origin: switch (own.found.kind) {
    BookFoundCoverKind.file => CoverOrigin.file,
    BookFoundCoverKind.library => CoverOrigin.library,
    BookFoundCoverKind.source => CoverOrigin.source,
    BookFoundCoverKind.none => CoverOrigin.none,
  },
  from: own.found.name_,
);
