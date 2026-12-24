import 'dart:async';

import 'package:flutter/widgets.dart';

import '../data/catalog.dart';
import '../domain/reader_citation.dart';
import 'details.dart';
import 'grown_from.dart';
import 'library_session.dart';
import 'reading_session.dart';
import 'shelves.dart';

typedef BookStart = ({String? href, bool listen});

class OverReader {
  const OverReader({
    required this.from,
    required this.saved,
    required this.back,
    required this.leave,
  });

  factory OverReader.of(
    BuildContext reader,
    ReadingSession r, {
    required Growth? from,
    required Future<void> Function(int section, int offset) load,
    required ValueChanged<VoidCallback> leave,
  }) {
    if (r.focus) r.pause();
    final home = ModalRoute.of(reader);
    void uncover() =>
        Navigator.of(reader).popUntil((route) => identical(route, home));
    return OverReader(
      from: from,
      saved: _saved(r),
      back: (start) async {
        uncover();
        final section = r.edition.chapters.indexOf(start.href ?? '');
        if (section >= 0) await load(section, 0);
        if (start.listen && !r.listening) r.listen();
      },
      leave: (next) {
        uncover();
        leave(next);
      },
    );
  }

  Widget page(
    LibrarySession session,
    CatalogBook book, {
    required BookAction open,
    required void Function(
      CatalogBook book, {
      String? href,
      ReaderCitation? citation,
      bool listen,
    })
    read,
  }) {
    final own = book.id;
    return BookDetails(
      session,
      book,
      (other) => leave(() => open(other)),
      (chosen, href, [citation]) => chosen.id == own
          ? unawaited(back((href: href, listen: false)))
          : leave(() => read(chosen, href: href, citation: citation)),
      listen: (chosen) => chosen.id == own
          ? unawaited(back((href: null, listen: true)))
          : leave(() => read(chosen, listen: true)),
      saved: saved,
    );
  }

  final Growth? from;
  final Future<void> saved;
  final Future<void> Function(BookStart start) back;
  final ValueChanged<VoidCallback> leave;

  static Future<void> _saved(ReadingSession r) async {
    try {
      await r.save();
    } on Object {
      return;
    }
  }
}
