import 'dart:async';
import 'dart:math';

import 'package:flutter/foundation.dart';

import '../../domain/arrival.dart';
import '../../domain/book_facts.dart';
import '../../domain/record_search.dart';
import '../../domain/wire_values.dart' show ApiFailure;
import 'door.dart';
import 'files.dart';
import 'shown.dart';

class AddingQueue extends ChangeNotifier {
  AddingQueue(this.door, this.files, this.shown, {this.arrived});
  static const atOnce = 2, steady = 1024 * 1024;
  static const _checks = Duration(seconds: 1), _looks = Duration(seconds: 3);
  static const _seldom = Duration(seconds: 30);
  static const _lasting = 10, _patience = 40, _thinking = 40;

  final AddingDoor door;
  final AddingFiles files;
  final ShownArrivals shown;
  final VoidCallback? arrived;

  final _items = <String, Arrival>{};
  final _files = <String, AddingFile>{};
  final _touched = <String, int>{};
  final _busy = <String>{};
  final _leaving = <String, String?>{};
  AddingLimits limits = const AddingLimits();
  bool mayAdd = false, mayLookUp = false;
  bool _closed = false, _away = false, _started = false;
  int _tick = 0, _failures = 0, _looking = 0, _waited = 0;
  Timer? _next, _poll, _tell;

  bool get away => _away;
  bool get looksUp => mayAdd && mayLookUp;

  List<Arrival> get arrivals => [for (final item in _items.values) _seen(item)];

  List<ArrivalGroup> get cards =>
      [...ArrivalGroup.of(arrivals).where((group) => shown.has(group.id))]
        ..sort((one, other) => shown.older(one.id, other.id));

  String? get offer =>
      cards.reversed.where((card) => card.offersAi > 0).firstOrNull?.id;

  ArrivalGroup? group(String id) =>
      ArrivalGroup.of(arrivals).where((group) => group.id == id).firstOrNull;

  Arrival? operator [](String key) => switch (_items[key]) {
    final item? => _seen(item),
    null => null,
  };

  Arrival? ofBook(String book) =>
      arrivals.where((item) => item.book?.id == book).firstOrNull;

  Arrival _seen(Arrival item) {
    if (item.stage == ArrivalStage.sending && !_files.containsKey(item.key)) {
      return item.at(ArrivalStage.needsFile);
    }
    return _away && item.moving ? item.at(ArrivalStage.paused) : item;
  }

  Future<void> start() async {
    if (_closed || _started) return;
    try {
      await shown.load();
      await _refresh();
      final kept = await files.kept();
      if (_closed) return;
      _started = true;
      for (final MapEntry(key: key, value: file) in kept.entries) {
        final item = _items[key];
        if (item != null && _spent(item) || !mayAdd) {
          unawaited(file.forget());
          continue;
        }
        _files[key] = file;
        if (item == null) _put(_fresh(key, file));
      }
      _settle();
      _pump();
      _watch();
    } on ApiFailure catch (failure) {
      if (failure.unavailable && failure.code != 'cancelled') {
        _rest(start);
      }
    }
  }

  Arrival _fresh(String key, AddingFile file) =>
      Arrival(key: key, file: file.name, bytes: file.bytes);

  Future<void> add(List<AddingFile> chosen) async {
    if (chosen.isEmpty || _closed) return;
    final group = 'wp-${_name()}';
    await shown.hide([
      for (final old in cards)
        if (old.settled) old.id,
    ]);
    await shown.show(group);
    for (final (index, file) in chosen.indexed) {
      final key = '${ArrivalKey(group, index)}';
      final item = _fresh(key, file);
      final problem = limits.refuses(file.name, file.bytes);
      _items[key] = problem == null ? item : item.refused(problem);
      if (problem != null) unawaited(file.forget());
    }
    _settle();
    for (final (index, file) in chosen.indexed) {
      final key = '${ArrivalKey(group, index)}';
      final item = _items[key];
      if (item == null) unawaited(file.forget());
      if (item?.stage != ArrivalStage.waiting) continue;
      final kept = await files.keep(key, file);
      if (_closed) return;
      if (!_items.containsKey(key)) {
        unawaited(kept.forget());
        continue;
      }
      _files[key] = kept;
      _pump();
    }
  }

  static String _name() {
    const letters = 'abcdefghijklmnopqrstuvwxyz0123456789';
    final random = Random.secure();
    return List.generate(12, (_) => letters[random.nextInt(36)]).join();
  }

  bool holds(String key) => _files.containsKey(key);

  Future<bool> resume(String key, AddingFile file) async {
    final item = _items[key];
    if (item == null || file.name != item.file || file.bytes != item.bytes) {
      await file.forget();
      return false;
    }
    final kept = await files.keep(key, file);
    if (_items.containsKey(key)) {
      _files[key] = kept;
    } else {
      unawaited(kept.forget());
    }
    _settle();
    _pump();
    return true;
  }

  Future<void> retry(String key, [AddingFile? chosen]) async {
    final item = _items[key];
    final file = chosen ?? _files[key];
    if (item == null || file == null || _busy.contains(key)) return;
    final next = '${item.place.next}';
    if (item.id case final id?) {
      try {
        await door.remove(id);
      } on ApiFailure catch (failure) {
        if (failure.unavailable) rethrow;
      }
    }
    _drop(key);
    _items[next] = _fresh(next, file);
    _files[next] = await files.keep(next, file);
    _settle();
    _pump();
  }

  Future<void> putAway(String group) async {
    final gone = cards.where((card) => card.id == group).firstOrNull;
    await shown.hide([group]);
    for (final item in gone?.refused ?? const <Arrival>[]) {
      unawaited(forget(item.key));
    }
    _settle();
  }

  Future<void> opened(String book) async {
    final read = [
      for (final card in cards)
        if (card.single && card.items.single.book?.id == book) card.id,
    ];
    if (read.isEmpty) return;
    await shown.hide(read);
    _settle();
  }

  Future<void> forget(String key) async {
    final item = _items[key];
    if (item == null || !item.failed) return;
    _drop(key);
    _settle();
    if (item.id case final id?) {
      try {
        await door.remove(id);
      } on ApiFailure catch (_) {}
    }
  }

  Future<void> stop(Iterable<String> keys) async {
    final gone = [
      for (final key in keys)
        if (this[key] case final item? when item.stoppable || item.retry) item,
    ];
    if (gone.isEmpty) return;
    for (final item in gone) {
      if (item.id != null || _busy.contains(item.key)) {
        _leaving[item.key] = item.id;
      }
      _drop(item.key);
      _touched[item.key] = ++_tick;
    }
    await shown.hide([
      for (final group in {for (final item in gone) item.place.group})
        if (this.group(group) == null) group,
    ]);
    _settle();
    _pump();
  }

  Future<void> _leave(String key) async {
    try {
      final now = switch (_leaving[key]) {
        final id? => await door.read(id),
        null =>
          (await door.list()).items
              .where((item) => item.key == key)
              .firstOrNull,
      };
      if (_closed) return;
      if (now?.stage == ArrivalStage.sending || now?.failed == true) {
        await door.remove(now!.id!);
      } else if (now != null) {
        await shown.show(now.place.group);
        _put(now);
        if (now.readable) _tellLibrary();
      }
      _leaving.remove(key);
      _away = false;
      _failures = 0;
    } on ApiFailure catch (failure) {
      if (failure.unavailable) {
        _away = true;
        _rest(null);
      } else {
        _leaving.remove(key);
      }
    } finally {
      _busy.remove(key);
      _settle();
      _pump();
      _watch();
    }
  }

  Future<void> remove(String key) async {
    final id = _items[key]?.id;
    if (id == null) return;
    await door.remove(id);
    _drop(key);
    _settle();
    _tellLibrary();
  }

  Future<void> answer(String key, {BookChoice? choice, String? chosen}) =>
      _seek(
        key,
        (item) => door.answer(
          item.id!,
          item.question!.id,
          candidate: choice?.id,
          chosen: chosen,
        ),
      );

  Future<RecordsFound> search(String key, RecordSearch wanted) =>
      door.search(_items[key]!.id!, wanted);

  Future<void> choose(String key, RecordsFound among, BookChoice choice) =>
      _seek(
        key,
        (item) => door.answer(item.id!, among.question, candidate: choice.id),
      );

  Future<void> lookAgain(String key) =>
      _seek(key, (item) => door.lookAgain(item.id!));

  Future<void> backToFile(String key) =>
      _change(key, (item) => door.backToFile(item.id!));

  Future<void> _seek(
    String key,
    Future<Arrival> Function(Arrival item) ask,
  ) async {
    await _change(key, ask);
    _waited = 0;
    _watch();
  }

  Future<void> letAiLook({required bool on}) async {
    await door.letAiLook(on: on);
    if (on) _looking = _thinking;
    await look();
    _watch();
  }

  Future<void> undo(String key) => _change(key, (item) => door.undo(item.id!));

  Future<void> show(String key, {required bool everyone}) =>
      _change(key, (item) => door.show(item.id!, everyone: everyone));

  Future<void> _change(
    String key,
    Future<Arrival> Function(Arrival item) ask,
  ) async {
    final item = _items[key];
    if (item?.id == null) return;
    try {
      _put(await ask(item!));
      _settle();
      _tellLibrary();
    } on ApiFailure catch (failure) {
      if (failure.status == 409) await look();
      rethrow;
    }
  }

  Future<BookFacts> facts(String key) => door.facts(_items[key]!.id!);

  Future<BookFacts> write(String key, Map<String, Object?> values) async {
    BookFacts? after;
    for (final MapEntry(key: field, :value) in values.entries) {
      after = await door.write(_items[key]!.id!, field, value);
    }
    await _changed(key);
    return after ?? await facts(key);
  }

  Future<BookFacts> restore(String key, Iterable<String> fields) async {
    BookFacts? after;
    for (final field in fields) {
      after = await door.restore(_items[key]!.id!, field);
    }
    await _changed(key);
    return after ?? await facts(key);
  }

  Future<void> _changed(String key) async {
    try {
      _put(await door.read(_items[key]!.id!));
    } on ApiFailure catch (_) {}
    _settle();
    _tellLibrary();
  }

  Future<void> look() async {
    try {
      await _refresh();
    } on ApiFailure catch (_) {}
  }

  Future<void> _refresh() async {
    final asked = _tick;
    final shelf = await door.list();
    if (_closed) return;
    limits = shelf.limits;
    mayAdd = shelf.mayAdd;
    mayLookUp = shelf.mayLookUp;
    final there = {for (final item in shelf.items) item.key: item};
    bool stale(String key) =>
        _busy.contains(key) ||
        _leaving.containsKey(key) ||
        (_touched[key] ?? 0) > asked;
    var news = false;
    for (final item in there.values) {
      if (stale(item.key)) continue;
      news |= item.readable && _items[item.key]?.book != item.book;
      _put(item);
    }
    for (final item in _items.values.toList()) {
      if (item.id != null && !there.containsKey(item.key) && !stale(item.key)) {
        _drop(item.key);
      }
    }
    _settle();
    if (news && _started) _tellLibrary();
  }

  void _put(Arrival item) {
    if (_closed) return;
    _touched[item.key] = ++_tick;
    _items[item.key] = item;
    if (_spent(item)) _forgetFile(item.key);
  }

  static bool _spent(Arrival item) =>
      item.readable || item.failed && !item.retry;

  void _forgetFile(String key) {
    if (_files.remove(key) case final file?) unawaited(file.forget());
  }

  void _drop(String key) {
    _items.remove(key);
    _touched.remove(key);
    _forgetFile(key);
  }

  void _settle() {
    if (!_closed) notifyListeners();
  }

  void _tellLibrary() {
    if (_closed) return;
    _tell?.cancel();
    _tell = Timer(const Duration(milliseconds: 400), () => arrived?.call());
  }

  void _pump() {
    if (_closed || _next != null) return;
    for (final key in _leaving.keys.toList()) {
      if (!_busy.add(key)) continue;
      unawaited(_leave(key));
    }
    for (final item in _items.values.toList()) {
      if (_busy.length >= atOnce) return;
      final ready =
          item.stage == ArrivalStage.waiting ||
          item.stage == ArrivalStage.sending;
      if (!ready || _busy.contains(item.key) || !_files.containsKey(item.key)) {
        continue;
      }
      _busy.add(item.key);
      unawaited(_carry(item, _files[item.key]!));
    }
  }

  Future<void> _carry(Arrival item, AddingFile file) async {
    final key = item.key;
    try {
      final now = await _send(item, file);
      if (_leaving.containsKey(key)) _leaving[key] = now.id;
      if (_closed || !_items.containsKey(key)) return;
      if (now.readable) _tellLibrary();
    } on FileLost {
      _forgetFile(key);
      final known = _items[key];
      if (known != null && item.id == null && known.id == null) {
        _put(item.refused(ArrivalProblem.changed));
      }
    } on ApiFailure catch (failure) {
      _stumble(key, failure);
    } finally {
      _busy.remove(key);
      _settle();
      _pump();
      _watch();
    }
  }

  Future<Arrival> _send(Arrival item, AddingFile file) async {
    var now = item.id == null
        ? await door.announce(item.key, item.file, item.bytes)
        : item;
    final step = min(limits.part, steady);
    var moved = 0;
    _went(now);
    while (now.stage == ArrivalStage.sending && _items.containsKey(item.key)) {
      if (_closed) return now;
      final to = min(now.sent + step, now.bytes);
      final bytes = await file.part(now.sent, to);
      try {
        now = await door.send(now.id!, now.sent, bytes);
        moved = 0;
      } on ApiFailure catch (failure) {
        if (failure.code != 'upload_moved' || ++moved > 3) rethrow;
        now = await door.read(now.id!);
      }
      _went(now);
    }
    return now;
  }

  void _went(Arrival now) {
    if (!_items.containsKey(now.key)) return;
    _put(now);
    _failures = 0;
    _away = false;
    _settle();
  }

  void _stumble(String key, ApiFailure failure) {
    final item = _items[key];
    if (item == null || failure.code == 'cancelled' || failure.signedOut) {
      return;
    }
    if (failure.status == 404 && item.id != null) {
      _drop(key);
    } else if (failure.code == 'too_many_uploads') {
      _rest(null);
    } else if (failure.unavailable && failure.code != 'no_space') {
      _away = true;
      _rest(null);
    } else {
      final (problem, again) = switch (failure) {
        ApiFailure(code: 'no_space') => (ArrivalProblem.noSpace, true),
        ApiFailure(status: 413) => (ArrivalProblem.tooLarge, false),
        ApiFailure(status: 415) => (ArrivalProblem.unsupported, false),
        ApiFailure(status: 422) => (ArrivalProblem.damaged, false),
        ApiFailure(status: 403) => (ArrivalProblem.notAllowed, false),
        _ => (ArrivalProblem.server, true),
      };
      _put(item.refused(problem, retry: again));
    }
  }

  void _rest(Future<void> Function()? then) {
    if (_closed || _next != null) return;
    final wait = Duration(
      seconds: const [2, 4, 8, 16, 30][min(_failures++, 4)],
    );
    _next = Timer(wait, () {
      _next = null;
      then == null ? _pump() : unawaited(then());
    });
  }

  void hurry() {
    if (_next == null) return;
    _next!.cancel();
    _next = null;
    _failures = 0;
    _started ? _pump() : unawaited(start());
  }

  void _watch() {
    if (_closed || _poll != null) return;
    final wait = _pause();
    if (wait == null) return;
    _poll = Timer(wait, () async {
      _looking--;
      await look();
      _poll = null;
      _watch();
    });
  }

  Duration? _pause() {
    if (_items.values.any((item) => item.stage == ArrivalStage.checking)) {
      _looking = _lasting;
      _waited = 0;
      return _checks;
    }
    if (_items.values.any((item) => item.looking)) {
      return _waited++ < _patience ? _looks : _seldom;
    }
    _waited = 0;
    return _looking > 0 ? _looks : null;
  }

  @override
  void dispose() {
    _closed = true;
    _next?.cancel();
    _poll?.cancel();
    _tell?.cancel();
    super.dispose();
  }
}
