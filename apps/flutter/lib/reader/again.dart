import 'dart:async';

import 'package:flutter/widgets.dart';

import '../data/api.dart';
import '../data/catalog.dart';
import 'components.dart';
import 'library_session.dart';
import 'reading_session.dart';

const finishedPercent = 99;

extension Finished on CatalogBook {
  bool get over => finishedAt != null || percent >= finishedPercent;
}

Future<void> toTheBeginning(ReadingSession r) async {
  for (var tries = 0; tries < 2; tries++) {
    await r.load(0, 0);
    r.changed = true;
    r.journal.begin();
    if (await r.save()) return;
    await r.useRemote();
  }
  throw const ApiFailure(412, 'checkpoint_changed');
}

Future<void> startAtTheBeginning(
  LibrarySession session,
  CatalogBook book,
) async {
  final r = await ReadingSession.open(
    session.api,
    session.reader.id,
    book.id,
    null,
    book: book,
    downloads: session.downloads,
    waiting: session.waiting,
  );
  try {
    await toTheBeginning(r);
  } finally {
    r.dispose();
  }
}

Future<bool> beginAgain(
  BuildContext context,
  LibrarySession session,
  CatalogBook book, {
  required bool recording,
}) async {
  try {
    await session.browse.change(book.id, 'finished', false);
    if (!recording) await startAtTheBeginning(session, book);
    session.rememberReading(null);
    session.refresh();
    return true;
  } on Object catch (error) {
    if (context.mounted) toast(context, humanError(error));
    return false;
  }
}
