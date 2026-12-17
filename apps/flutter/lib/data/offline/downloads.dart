import 'dart:async';
import 'dart:convert';
import '../api.dart';
import '../catalog.dart';
import '../edition.dart';
import '../print_pages.dart';
import '../progress.dart';
import 'saved_books.dart';
import 'saved_copy.dart';

typedef Fraction = void Function(double value);

class Downloads {
  Downloads(this.books, this.api, this.reader, {required this.allowed});
  final SavedBooks books;
  final Api api;
  final String reader;
  final bool allowed;
  final _saving = <String>{};
  bool _keeping = false;
  bool _active = true;
  void dispose() {
    _active = false;
  }

  Future<void> save(CatalogBook book, double pixels, Fraction progress) async {
    if (book.loan != null || !allowed || api.isDisplay || !_active) {
      throw const ApiFailure(403, 'download_disabled');
    }
    if (!_saving.add(book.id)) return;
    try {
      final copy = await Editions(api).prepare(book.id);
      if (copy.layout == 'pdf-scan') throw const ApiFailure(422, 'scan');
      final place = await _optional(Progress(api, copy.id, reader).current);
      final data = await _base(book, copy, place);
      final kept = copy.layout == 'comic'
          ? await _comic(book, copy, data, pixels, progress)
          : await _text(copy, data, copy.chapters, progress);
      if (!kept) throw const ApiFailure(409, 'saved_change');
    } finally {
      _saving.remove(book.id);
    }
  }

  Future<Json> _base(
    CatalogBook book,
    Edition edition,
    Checkpoint? place,
  ) async {
    // Shelf and deep-link summaries omit loan ownership. Recheck the
    // current server detail before writing either kind of saved copy.
    final details = await Catalog(api).details(book.id);
    if (details['book'] is! Json || details['book']['loan'] != null) {
      throw const ApiFailure(403, 'download_disabled');
    }
    return {
      'bookId': book.id,
      'title': book.title,
      'author': ?book.author ?? details['book']['author'],
      'editionId': edition.id,
      'manifest': edition.manifest!,
      'savedAt': DateTime.now().millisecondsSinceEpoch ~/ 1000,
      if (place != null) 'place': encodePlace(place),
      'detail': details,
    };
  }

  Future<bool> _text(
    Edition copy,
    Json data,
    List<String> chapters,
    Fraction progress, {
    bool automatic = false,
    SavedCopy? previous,
  }) async {
    final client = Editions(api);
    final texts = <String, String>{};
    final marks = <String, List<Json>>{};
    final blocks = chapters.expand(copy.blocks).toList();
    await _batch(blocks, automatic ? 1 : 6, (block) async {
      final cached = previous?.text(block.id);
      texts[block.id] = cached == null
          ? await client.block(copy.id, block)
          : Editions.checkedBlock(cached, block);
      progress(texts.length / blocks.length);
    });
    for (final href in chapters) {
      final old = previous?.marks(href);
      final values = old != null && old.isNotEmpty
          ? old
          : await _optional(() => client.markup(copy.id, href));
      if (values != null && values.isNotEmpty) marks[href] = values;
    }
    if (!_active) return false;
    return books.keep({
      ...data,
      'texts': texts,
      if (marks.isNotEmpty) 'markup': marks,
    }, automatic: automatic);
  }

  Future<bool> _comic(
    CatalogBook book,
    Edition copy,
    Json data,
    double pixels,
    Fraction progress,
  ) async {
    final pages = PrintPages(api, copy.id);
    final layout = await pages.layoutJson();
    final printed = PrintPages.parseLayout(layout);
    final width = printed.widthFor(pixels);
    final next = await _optional(
      () => api.get(Operation.readerNextIssue, path: {'id': book.id}),
    );
    final count = printed.pages.length;
    if (!printed.comic || count == 0) {
      throw const ApiFailure(409, 'edition_changed');
    }
    return books.keep(
      {
        ...data,
        'pages': layout,
        'texts': <String, String>{},
        'layout': 'comic',
        'pageWidth': width,
        'next': ?next?['book'],
      },
      pages: () async {
        var done = 0, size = 0;
        await _batch(List.generate(count, (i) => i), 4, (i) async {
          final bytes = await pages.image(i, width);
          if (!_active) throw const ApiFailure(0, 'cancelled');
          final text = base64Encode(bytes);
          await books.files.put('page-${book.id}-${i + 1}', text);
          size += text.length;
          progress(++done / count);
        });
        return size;
      },
    );
  }

  /// A network read can keep chapter N and N+1. Never evict a manual
  /// download or an automatic copy that still owns an unsent position.
  Future<void> keepCurrent(
    CatalogBook book,
    Edition edition,
    Checkpoint place,
  ) async {
    if (book.loan != null ||
        !allowed ||
        !_active ||
        _keeping ||
        _saving.contains(book.id) ||
        api.isDisplay ||
        edition.layout == 'comic' ||
        edition.layout == 'pdf-scan') {
      return;
    }
    final index = edition.chapters.indexOf(place.href);
    if (index < 0) return;
    _keeping = true;
    try {
      final entries = await books.list();
      if (entries.any(
        (e) => e.id == book.id && !e.automatic || e.automatic && e.waiting,
      )) {
        return;
      }
      final wanted = edition.chapters.skip(index).take(2).toList();
      final old = await books.open(book.id);
      final previous = old?.edition == edition.id ? old : null;
      if (previous != null &&
          (previous.data['texts'] as Json).length ==
              wanted.expand(edition.blocks).length &&
          wanted
              .expand(edition.blocks)
              .every((block) => previous.text(block.id) != null)) {
        return;
      }
      final data = await _base(book, edition, place);
      await _text(
        edition,
        data,
        wanted,
        (_) {},
        automatic: true,
        previous: previous,
      );
    } catch (_) {
      /* Automatic caching may not interrupt a server read. */
    } finally {
      _keeping = false;
    }
  }

  Future<SavedCopy?> cached(String id, {String? edition}) async {
    try {
      final copy = await books.open(id);
      if (edition == null || copy?.edition == edition) return copy;
    } catch (_) {
      /* Preserve the original read failure. */
    }
    return null;
  }

  Future<int> sendPlaces() async {
    var sent = 0;
    try {
      await books.store.sendInTurn('places', () async {
        sent = await _sendPlaces();
      });
    } catch (_) {
      /* Storage may be unavailable. Retain the queued place. */
    }
    return sent;
  }

  Future<int> _sendPlaces() async {
    if (api.isDisplay || !_active) return 0;
    var sent = 0;
    try {
      for (final entry in (await books.list()).where((e) => e.waiting)) {
        if (!_active) return sent;
        final book = await books.open(entry.id);
        if (book == null || !book.waiting) continue;
        final mine = book.place!;
        final p = Progress(api, book.edition, reader);
        final remote = await p.current();
        if (!_active || (await Accounts(api).me()).id != reader || !_active) {
          return sent;
        }
        final expected = book.expectedRevision(remote);
        var current = remote;
        if (expected != null) {
          final result = await p.save(
            href: mine.href,
            offset: mine.offset,
            revision: expected,
          );
          if (result.moved) continue;
          current = result.current;
          sent++;
        }
        await books.place(
          entry.id,
          book.edition,
          current!,
          waiting: false,
          replacing: mine,
        );
        if (expected != null &&
            book.data['layout'] == 'comic' &&
            mine.href ==
                (book.layout?['pages'] as List?)?.lastOrNull?['href']) {
          await _optional(() => p.complete(mine.href, 'page'));
        }
      }
    } catch (_) {
      /* No acknowledgement means leave the position queued. */
    }
    return sent;
  }
}

Future<T?> _optional<T>(Future<T> Function() get) async {
  try {
    return await get();
  } on ApiFailure catch (e) {
    if (e.signedOut || e.status == 403) rethrow;
    return null;
  }
}

Future<void> _batch<T>(
  List<T> items,
  int limit,
  Future<void> Function(T item) task,
) async {
  var cursor = 0;
  Future<void> worker() async {
    while (cursor < items.length) {
      try {
        await task(items[cursor++]);
      } catch (_) {
        cursor = items.length;
        rethrow;
      }
    }
  }

  // Await all outstanding writes before cleanup, including after failure.
  await Future.wait(List.generate(limit, (_) => worker()));
}
