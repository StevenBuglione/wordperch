import 'dart:async';

import '../data/api.dart';
import '../data/catalog.dart';
import '../data/edition.dart';
import '../data/notes.dart';
import '../data/offline/downloads.dart';
import '../data/offline/saved_copy.dart';
import '../data/print_pages.dart';
import '../data/progress.dart';
import '../data/reading_journal.dart';
import '../data/reading_settings.dart';
import '../data/waiting_places.dart';
import '../data/which_reading.dart';
import '../domain/text_anchor.dart';
import 'page_layout.dart';
import 'reading_session.dart';
import 'ready_chapter.dart';
import 'words_ahead.dart';

typedef _Place = ({String href, int offset});

Future<ReadingSession> openReading(
  Api api,
  String reader,
  String id,
  String? target, {
  Annotations? annotations,
  SavedCopy? saved,
  Downloads? downloads,
  CatalogBook? book,
  ReadyChapter? ready,
  WaitingPlaces? waiting,
}) async {
  final editions = Editions(api, saved: saved);
  final edition = await editions.prepare(id);
  if (edition.chapters.isEmpty) throw const ApiFailure(422, 'no_text');
  final fixed = edition.layout == 'comic' || edition.layout == 'pdf-scan';
  final print = fixed
      ? await PrintPages(api, edition.id, saved: saved).layout()
      : null;
  if (print != null &&
      print.pages.any((p) => !edition.chapters.contains(p.href))) {
    throw const ApiFailure(409, 'edition_changed');
  }
  final progress = Progress(api, edition.id, reader);
  if (saved == null) await downloads?.sendLeft(id);
  final place = saved == null
      ? await progress.current()
      : _first(saved.place, unnamed: saved.unnamed);
  final r = ReadingSession(
    id,
    editions,
    edition,
    ReadingJournal(
      progress,
      place,
      first: edition.chapters.first,
      reading: saved?.reading,
      asked: saved?.asked,
    ),
    await ReadingSettings.open(
      id,
      reader: reader,
      series: print?.comic == true ? print!.comicKey(id) : null,
    ),
  );
  r.downloads = downloads;
  r.waiting = waiting;
  r.book = book;
  if (book != null) r.saving.details = r.chapters.read();
  r.notes = annotations ?? Annotations(api, reader);
  r.print = print;
  try {
    final left = await _left(waiting, id, edition, place, progress.began);
    if (left?.begins ?? false) r.journal.begin();
    await _start(r, target, left?.place ?? place, ready);
    if (left != null && target == null) r.changed = true;
    return r;
  } on Object catch (_) {
    r.dispose();
    rethrow;
  }
}

Checkpoint? _first(Checkpoint? place, {required bool unnamed}) =>
    place == null || !unnamed
    ? place
    : (
        href: place.href,
        offset: place.offset,
        revision: 0,
        device: place.device,
        at: place.at,
      );

Future<({Checkpoint place, bool begins})?> _left(
  WaitingPlaces? waiting,
  String book,
  Edition edition,
  Checkpoint? place,
  int? began,
) async {
  final left = await waiting?.of(book);
  if (left == null) return null;
  final over = left.reading.isOver(began, revision: left.revision);
  if (over && !WaitingPlaces.ours(left, place)) return null;
  if (left.edition != edition.id ||
      !edition.chapters.contains(left.href) ||
      !WaitingPlaces.wins(left, place)) {
    await waiting?.sent(book);
    return null;
  }
  return (
    place: (
      href: left.href,
      offset: left.offset,
      revision: place?.revision ?? 0,
      device: null,
      at: left.at,
    ),
    begins: left.reading.begins && !over,
  );
}

Future<void> _start(
  ReadingSession r,
  String? target,
  Checkpoint? place,
  ReadyChapter? ready,
) async {
  final edition = r.edition;
  if (edition.layout == 'pdf' && r.look.original) {
    try {
      r.print = await r.images.layout();
    } on ApiFailure catch (e) {
      if (e.signedOut) rethrow;
    }
  }
  final (href: anchor, :offset) = _opensAt(edition, target, place);
  final section = edition.chapters.indexOf(anchor);
  if (section < 0) throw const ApiFailure(409, 'edition_changed');
  if (ready != null &&
      target == null &&
      !r.original &&
      ready.matches(r.bookId, edition, anchor) &&
      validOffsets(ready.source, offset, offset)) {
    r.section = section;
    r.show(ready.source, offset);
    r.markup = ready.markup;
    r.pages = PageLayoutCache(ready.pages.current);
    if (r.sections.isEmpty) r.sections = ready.sections;
  } else {
    await r.load(section, offset);
  }
  if (r.book case final book? when target == null) {
    r.stopped.lookBack(book, place);
  }
  if (target == null && !r.original) {
    r.focus = r.look.way == ReadingWay.focus;
    r.listening = r.look.way == ReadingWay.listen;
    await r.toWords();
  }
  r.changed = false;
  if (target == null && !r.original) {
    r.saving.keep(
      place ??
          (href: r.href, offset: r.offset, revision: 0, device: null, at: null),
    );
  }
  r.recordReading();
}

_Place _opensAt(Edition edition, String? target, Checkpoint? place) {
  if (target == null) {
    return (
      href: place?.href ?? edition.chapters.first,
      offset: place?.offset ?? 0,
    );
  }
  final split = target.lastIndexOf('#');
  if (edition.chapters.contains(target) || split <= 0) {
    return (href: target, offset: 0);
  }
  final offset = int.tryParse(target.substring(split + 1)) ?? -1;
  if (offset < 0) throw const ApiFailure(409, 'invalid_anchor');
  return (href: target.substring(0, split), offset: offset);
}
