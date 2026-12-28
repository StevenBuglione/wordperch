import 'dart:async';
import 'dart:convert';
import 'dart:typed_data';

import '../../domain/waiting_writes.dart';
import '../api.dart';
import '../asked_place.dart';
import '../audiobooks.dart';
import '../catalog.dart';
import '../edition.dart';
import '../network.dart';
import '../print_pages.dart';
import '../progress.dart';
import '../which_reading.dart';
import 'kept_item.dart';
import 'kept_recordings.dart';
import 'kept_shelf.dart';
import 'later_tries.dart';
import 'left_finishes.dart';
import 'left_places.dart';
import 'picture_keeper.dart';
import 'saved_books.dart';
import 'saved_copy.dart';
import 'sound_carrier.dart';
import 'sound_files.dart';
import 'sound_keeper.dart';

typedef Fraction = void Function(double value);

const _textShare = .6;

class Downloads {
  Downloads(
    this.books,
    this.api,
    this.reader, {
    required this.allowed,
    Network? network,
    SoundFiles? sounds,
    SoundCarrier? carrier,
  }) : network = network ?? Network() {
    if (sounds != null) {
      final kept = KeptRecordings(books.store, sounds, books.owner);
      keeper = SoundKeeper(
        kept,
        KeptShelf(api, reader, kept),
        this.network,
        carrier: carrier,
      );
    }
  }
  final Network network;
  SoundKeeper? keeper;
  AudiobookShelf get recordings => keeper?.shelf ?? AudiobookShelf(api, reader);
  late final _pictures = PictureKeeper(books, api);
  late final left = LeftPlaces(books.store, books.owner, api, reader);
  late final finishes = LeftFinishes(books.store, books.owner);
  final SavedBooks books;
  final Api api;
  final String reader;
  final bool allowed;
  final _saving = <String>{}, _earlier = <String>{};
  int _window = 0;
  bool _active = true;
  void Function(ApiFailure refusal)? held;
  late final _tries = LaterTries(() => unawaited(sendPlaces()));
  void Function()? _unwatch;
  double Function()? _pixels;
  bool _filling = false, _again = false, _checking = false;

  void dispose() {
    _active = false;
    _tries.dispose();
    _unwatch?.call();
    keeper?.dispose();
  }

  bool get _keepsPictures => allowed && _active && !api.isDisplay;

  void watchPictures(double Function() pixels) {
    if (!_keepsPictures || _unwatch != null) return;
    _pixels = pixels;
    _unwatch = network.listen(() {
      unawaited(fillPictures(pixels()));
      unawaited(carryOn());
    });
    unawaited(fillPictures(pixels()));
    keeper?.carryOn();
  }

  Future<void> carryOn() async {
    if (!_keepsPictures) return;
    await sendHeard();
    keeper?.carryOn();
  }

  Future<int> sendHeard() async {
    final shelf = keeper?.shelf;
    if (shelf == null || api.isDisplay || !_active) return 0;
    var sent = 0;
    try {
      await books.store.sendInTurn('heard', () async {
        sent = await shelf.sendAll();
      });
    } on Object catch (_) {}
    return sent;
  }

  Future<List<KeptItem>> items() async =>
      _newestFirst([...await books.list(), ...?await keeper?.kept.list()]);

  Future<List<KeptItem>> stored() async =>
      _newestFirst([...await items(), ...?await keeper?.kept.started()]);

  static List<KeptItem> _newestFirst(List<KeptItem> items) =>
      items..sort((a, b) => b.date.compareTo(a.date));

  Future<int> remove([KeptItem? item]) async {
    var stayed = 0;
    final sound = item is KeptRecording || item is StartedRecording;
    if (!sound) {
      await _leaveEarlier(item?.id);
      stayed += await books.remove(item?.id);
    }
    if (item != null && !sound) return stayed;
    if (keeper case final keeper?) {
      await sendHeard();
      for (final one in await keeper.kept.all()) {
        if (item != null && one.id != item.id) continue;
        if (one.waiting &&
            !keeper.shelf.refused(one.id) &&
            !keeper.shelf.isEarlier(one)) {
          stayed++;
        } else {
          await _dropRecording(one);
        }
      }
    }
    return stayed;
  }

  Future<void> _leaveEarlier(String? id) async {
    for (final entry in await books.list()) {
      if ((id == null || entry.id == id) && _earlier.remove(entry.id)) {
        await _drop(entry);
      }
    }
  }

  Future<Uint8List?> cover(String id) async =>
      await books.cover(id) ?? await keeper?.kept.cover(id);

  Future<bool> _quietly() async => _keepsPictures && await network.unmetered();

  Future<void> fillPictures(double pixels) async {
    _again = true;
    if (_filling) return;
    _filling = true;
    while (_again) {
      _again = false;
      try {
        await _fillLacking(pictureWidth(pixels));
      } on Object catch (_) {}
    }
    _filling = false;
  }

  Future<void> _fillLacking(int width) async {
    if (!await _quietly()) return;
    for (final entry in (await books.list()).where((e) => e.lacksPictures)) {
      if (_saving.contains(entry.id)) continue;
      await _pictures.fill(entry.id, entry.edition, width, _quietly);
    }
  }

  Future<void> save(CatalogBook book, double pixels, Fraction progress) async {
    if (book.loan != null || !allowed || api.isDisplay || !_active) {
      throw const ApiFailure(403, 'download_disabled');
    }
    if (!_saving.add(book.id)) return;
    try {
      final copy = await Editions(api).prepare(book.id, opening: false);
      if (copy.layout == 'pdf-scan') throw const ApiFailure(422, 'scan');
      final there = Progress(api, copy.id, reader);
      final place = await _optional(there.current);
      final data = await _base(
        book,
        copy,
        place,
        reading: (known: there.began, begins: false),
        notice: copy.placeNotice,
      );
      final comic = copy.layout == 'comic';
      final kept = comic
          ? await _comic(book, copy, data, pixels, progress)
          : await _text(
              copy,
              data,
              copy.chapters,
              (done) => progress(done * _textShare),
            );
      if (!kept) throw const ApiFailure(409, 'saved_change');
      if (!comic) {
        await _pictures.fill(
          book.id,
          copy.id,
          pictureWidth(pixels),
          () async => _keepsPictures,
          workers: 4,
          progress: (done) => progress(_textShare + done * (1 - _textShare)),
        );
      }
    } finally {
      _saving.remove(book.id);
    }
  }

  Future<Json> _base(
    CatalogBook book,
    Edition edition,
    Checkpoint? place, {
    required WhichReading reading,
    Future<Json?>? opened,
    String? notice,
  }) async {
    final details = await (opened ?? Catalog(api).details(book.id));
    final entry = details?['book'];
    if (entry is! Json || entry['loan'] != null) {
      throw const ApiFailure(403, 'download_disabled');
    }
    return {
      'bookId': book.id,
      'title': book.title,
      'author': ?book.author ?? entry['author'],
      'editionId': edition.id,
      'manifest': edition.manifest!,
      'savedAt': DateTime.now().millisecondsSinceEpoch ~/ 1000,
      if (place != null) 'place': encodePlace(place),
      ...reading.kept,
      'detail': details,
      'placeNotice': ?notice,
    };
  }

  Future<bool> _text(
    Edition copy,
    Json data,
    List<String> chapters,
    Fraction progress, {
    bool Function()? current,
    SavedCopy? previous,
  }) async {
    final client = Editions(api);
    final texts = <String, String>{};
    final marks = <String, List<Json>>{};
    final blocks = chapters.expand(copy.blocks).toList();
    var listed = true;
    await _batch(blocks, current == null ? 6 : 1, (block) async {
      if (current != null && !current()) throw const ApiFailure(0, 'cancelled');
      final cached = previous?.text(block.id);
      texts[block.id] = cached == null
          ? await client.block(copy.id, block)
          : Editions.checkedBlock(cached, block);
      progress(texts.length / blocks.length);
    });
    for (final href in chapters) {
      final old = (previous?.data['markup'] as Json?)?.containsKey(href) == true
          ? previous!.marks(href)
          : null;
      final values = old ?? await _optional(() => client.markup(copy.id, href));
      if (values == null) listed = false;
      if (values != null && values.isNotEmpty) marks[href] = values;
    }
    if (!_active) return false;
    return books.keep(
      {...data, 'texts': texts, if (marks.isNotEmpty) 'markup': marks},
      automatic: current != null,
      listed: listed,
      current: current,
    );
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

  bool _eligible(CatalogBook book, Edition edition) =>
      allowed &&
      _active &&
      !api.isDisplay &&
      book.loan == null &&
      edition.layout != 'comic' &&
      edition.layout != 'pdf-scan';

  Future<String?> localText(
    CatalogBook book,
    Edition edition,
    String href,
  ) async {
    if (!_eligible(book, edition)) return null;
    final file = await cached(book.id, edition: edition.id);
    if (file == null || !_active) return null;
    try {
      return await Editions(api, saved: file).chapter(edition, href);
    } on Object {
      return null;
    }
  }

  Future<void> keepCurrent(
    CatalogBook book,
    Edition edition,
    Checkpoint place, {
    String? source,
    Future<Json?>? details,
    Future<List<Json>?>? markup,
    bool placed = false,
    WhichReading reading = anyReading,
  }) async {
    await _keepWindow(
      book,
      edition,
      place,
      source: source,
      details: details,
      markup: markup,
      placed: placed,
      reading: reading,
    );
    if (_pixels case final pixels?) unawaited(fillPictures(pixels()));
  }

  Future<void> _keepWindow(
    CatalogBook book,
    Edition edition,
    Checkpoint place, {
    String? source,
    Future<Json?>? details,
    Future<List<Json>?>? markup,
    bool placed = false,
    WhichReading reading = anyReading,
  }) async {
    if (!_eligible(book, edition) || _saving.contains(book.id)) return;
    final index = edition.chapters.indexOf(place.href);
    if (index < 0) return;
    final window = ++_window;
    bool current() =>
        _active && window == _window && !_saving.contains(book.id);
    try {
      await _nameChapters(book, edition, details);
      final entries = await books.list();
      if (!current() ||
          entries.any(
            (e) => e.id == book.id && !e.automatic || e.automatic && e.waiting,
          )) {
        return;
      }
      final wanted = edition.chapters.skip(index).take(2).toList();
      final old = await books.open(book.id);
      if (!current() || old?.waiting == true) return;
      final previous = old?.edition == edition.id ? old : null;
      final notice = placed ? null : edition.placeNotice;
      final data = await _base(
        book,
        edition,
        place,
        reading: reading,
        opened: details,
        notice: notice,
      );
      if (!current()) return;
      final blocks = wanted.expand(edition.blocks).toList();
      final texts = <String, String>{};
      final styles = <String, List<Json>>{};
      if (previous != null) {
        for (final block in blocks) {
          final value = _verifiedText(previous, block);
          if (value != null) texts[block.id] = value;
        }
        for (final href in wanted) {
          final marks = previous.marks(href);
          if (marks.isNotEmpty) styles[href] = marks;
        }
        if (previous.place == place &&
            previous.reading == reading &&
            previous.data['placeNotice'] == notice &&
            texts.length == blocks.length &&
            (previous.data['texts'] as Json).length == blocks.length) {
          return;
        }
      }
      if (source != null) {
        for (final block in edition.blocks(place.href)) {
          texts[block.id] = Editions.checkedBlock(
            source.substring(block.start, block.end),
            block,
          );
        }
        final marks = await markup;
        if (!current()) return;
        if (marks != null) styles[place.href] = marks;
      }
      final seed = {...data, 'texts': texts, 'markup': styles};
      if (source != null) {
        final kept = await books.keep(seed, automatic: true, current: current);
        if (!kept || !current() || texts.length == blocks.length) return;
      }
      await _text(
        edition,
        data,
        wanted,
        (_) {},
        current: current,
        previous: SavedCopy(seed, books.files),
      );
    } on Object catch (_) {}
  }

  Future<void> _nameChapters(
    CatalogBook book,
    Edition edition,
    Future<Json?>? opened,
  ) async {
    final detail = await opened, entry = detail?['book'];
    if (detail == null || entry is! Json || !_active) return;
    if (entry['id'] != book.id || entry['loan'] != null) return;
    await books.renameChapters(book.id, edition.id, detail);
  }

  String? _verifiedText(SavedCopy copy, Block block) {
    final value = copy.text(block.id);
    if (value == null) return null;
    try {
      return Editions.checkedBlock(value, block);
    } on ApiFailure {
      return null;
    }
  }

  Future<SavedCopy?> cached(String id, {String? edition}) async {
    try {
      final copy = await books.open(id);
      if (edition == null || copy?.edition == edition) return copy;
    } on Object catch (_) {}
    return null;
  }

  Future<bool> _refused(String id) async {
    try {
      await api.call(Operation.bookDetail, path: {'id': id});
      return false;
    } on ApiFailure catch (failure) {
      if (_unanswered(failure)) rethrow;
      if (failure.status != 404 || failure.code != 'book_not_found') {
        return false;
      }
    }
    return _signedIn();
  }

  Future<void> _drop(SavedEntry entry) async {
    if (entry.waiting && !entry.unnamed) {
      final copy = await cached(entry.id, edition: entry.edition);
      if (copy != null && copy.waiting) await left.keep(copy);
    }
    await books.drop(entry.id);
  }

  Future<void> _dropRecording(KeptRecording one) async {
    final sounds = keeper;
    if (sounds == null) return;
    if (one.waiting) await sounds.shelf.setAside(one.id);
    await sounds.stop(one.id);
  }

  Future<bool> _signedIn() async =>
      _active && (await Accounts(api).me()).id == reader && _active;

  Future<void> dropRefused() async {
    if (api.isDisplay || !_active || _checking) return;
    _checking = true;
    try {
      for (final entry in await books.list()) {
        if (!_active) return;
        if (_saving.contains(entry.id)) continue;
        if (await _refused(entry.id)) await _drop(entry);
      }
      for (final one in await keeper?.kept.all() ?? const <KeptRecording>[]) {
        if (!_active) return;
        if (await _refused(one.book.id)) await _dropRecording(one);
      }
    } on Object catch (_) {
    } finally {
      _checking = false;
    }
  }

  Future<void> reached() async {
    await sendPlaces();
    await dropRefused();
  }

  Future<int> sendPlaces() async {
    var sent = 0;
    try {
      await books.store.sendInTurn('places', () async {
        sent = await _sendPlaces();
      });
    } on Object catch (_) {}
    return sent + await sendHeard();
  }

  Future<bool> waits(String book) async =>
      await left.holds(book) || (await books.open(book))?.waiting == true;

  Future<void> sendLeft(String book) async {
    try {
      if (api.isDisplay) return;
      final held = await left.holds(book);
      final asked = (await cached(book))?.asked != null;
      if (!held && !asked) return;
      await books.store
          .sendInTurn('places', () async {
            if (held) {
              await left.send(refused: _refused, mine: _signedIn, only: book);
            }
            if (asked) await _sendAsked(book);
          })
          .timeout(const Duration(seconds: 3));
    } on Object catch (_) {}
  }

  Future<void> _sendAsked(String book) async {
    for (final entry in await books.list()) {
      if (entry.id == book && entry.waiting) await _sendPlace(entry);
    }
  }

  Future<int> _sendPlaces() async {
    if (api.isDisplay || !_active) return 0;
    var sent = 0;
    ApiFailure? refusal;
    void later(ApiFailure answer) {
      if (answer.status != 0) refusal ??= answer;
    }

    try {
      sent += await left.send(refused: _refused, mine: _signedIn, held: later);
    } on ApiFailure catch (failure) {
      later(failure);
    } on Object catch (_) {}
    try {
      await finishes.send(api, refused: _refused, mine: _signedIn, held: later);
    } on ApiFailure catch (failure) {
      later(failure);
    } on Object catch (_) {}
    var waiting = const <SavedEntry>[];
    try {
      waiting = (await books.list()).where((e) => e.waiting).toList();
    } on Object catch (_) {}
    for (final entry in waiting) {
      if (!_active) return sent;
      try {
        if (await _sendPlace(entry)) sent++;
      } on ApiFailure catch (failure) {
        if (!neverStorable(failure)) later(failure);
        if (_unanswered(failure)) break;
      } on Object catch (_) {}
    }
    if (_active) _tries.after(refusal);
    if (refusal case final answer? when _active) held?.call(answer);
    return sent;
  }

  static bool _unanswered(ApiFailure failure) =>
      failure.status == 0 || failure.signedOut || failure.status == 429;

  Future<bool> _sendPlace(SavedEntry entry) async {
    if (await _refused(entry.id)) {
      await _drop(entry);
      return false;
    }
    var book = await books.open(entry.id);
    if (book == null || !book.waiting) return false;
    final p = Progress(api, book.edition, reader);
    if (book.asked != null) {
      if (!await _signedIn()) return false;
      final settled = await _settle(p, book);
      if (settled == null || settled) return settled ?? false;
      book = await books.open(entry.id);
      if (book == null || !book.waiting) return false;
    }
    final mine = book.place!;
    final remote = await p.current();
    if (!await _signedIn()) return false;
    if (book.isEarlier(p.began)) {
      _earlier.add(entry.id);
      return false;
    }
    if (book.unnamed && remote != null && book.beyond(remote)) return false;
    final expected = book.expectedRevision(remote);
    var current = remote;
    if (expected != null) {
      final result = await p.save(
        href: mine.href,
        offset: mine.offset,
        revision: expected,
        reading: book.reading,
      );
      if (result.moved) return false;
      current = result.current;
    }
    await books.place(
      entry.id,
      book.edition,
      current!,
      waiting: false,
      replacing: mine,
      reading: (known: p.began, begins: false),
    );
    if (expected == null) return false;
    await _finishComic(p, book);
    return true;
  }

  Future<bool?> _settle(Progress p, SavedCopy book) async {
    final mine = book.place!;
    final settled = await p.askAgain(
      book.asked,
      href: mine.href,
      offset: mine.offset,
      revision: mine.revision,
      reading: book.reading,
    );
    if (settled == null) return false;
    final kept = await books.place(
      book.id,
      book.edition,
      (
        href: mine.href,
        offset: mine.offset,
        revision: settled.revision,
        device: null,
        at: null,
      ),
      waiting: !settled.all,
      replacing: mine,
      instead: book.reading,
      reading: settled.reading,
    );
    if (!kept) return null;
    if (settled.all) await _finishComic(p, book);
    return settled.all;
  }

  Future<void> _finishComic(Progress p, SavedCopy book) async {
    final href = book.place!.href;
    final last = (book.layout?['pages'] as List?)?.lastOrNull as Json?;
    if (book.data['layout'] == 'comic' && href == last?['href']) {
      await _optional(() => p.complete(href, 'page'));
    }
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
      } on Object catch (_) {
        cursor = items.length;
        rethrow;
      }
    }
  }

  await Future.wait(List.generate(limit, (_) => worker()));
}
