import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:uuid/uuid.dart';

import '../../data/api.dart' show ApiFailure;
import '../../data/catalog.dart';
import '../../data/quiet_questions.dart';
import '../../domain/quiet_question.dart';
import '../library_session.dart';
import '../reading_session.dart';
import '../returning/visit.dart';
import 'chapter_ends.dart';

class QuietDesk extends ChangeNotifier {
  QuietDesk(this.r, this.book, this.source, {this.visit}) {
    visit?.addListener(_visited);
    _open[r] = this;
    unawaited(_begin());
  }

  static final _open = Expando<QuietDesk>();
  static QuietDesk? at(ReadingSession r) => _open[r];

  static QuietDesk? of(
    LibrarySession session,
    CatalogBook book,
    ReadingSession r, {
    ReturnVisit? visit,
  }) {
    final source = session.quietQuestions;
    if (source == null || session.offline) return null;
    if (book.loan != null || r.original) return null;
    return QuietDesk(r, book.id, source, visit: visit);
  }

  final ReadingSession r;
  final String book;
  final QuietQuestions source;
  final ReturnVisit? visit;

  static const lookingBack = -1;
  static const _glance = Duration(seconds: 1);

  QuietLine? _line;
  int? _place, _lookedAt, _chosen;
  bool _stopped = false, _told = false, _closed = false;
  final _operation = const Uuid().v4();
  Timer? _looking;
  Future<void> _sending = Future.value();

  int? get chosen => _chosen;
  bool get stopped => _stopped;
  bool get told => _told;

  QuietLine? under(int section) => switch (_place) {
    final place? => section == place ? _line : null,
    null when section == lookingBack || r.endsChapter(section) => _line,
    null => null,
  };

  Future<void> _begin() async {
    try {
      final found = await source.look(book);
      if (_closed || (visit?.leaf ?? false)) return;
      _line = found;
      notifyListeners();
    } on Object catch (_) {}
  }

  void _visited() {
    if (visit!.leaf && _place == null && _line != null) _drop();
  }

  void _drop() {
    _lookAway();
    _line = null;
    if (!_closed) notifyListeners();
  }

  void seen(int section, {required bool on}) {
    if (!on) {
      if (_lookedAt == section) _lookAway();
      return;
    }
    if (_told || _lookedAt != null || under(section) == null) return;
    _lookedAt = section;
    _looking = Timer(_glance, () {
      _lookAway();
      final line = under(section);
      if (_closed || line == null) return;
      _told = true;
      _place = section;
      notifyListeners();
      unawaited(_send(() => source.shown(book, line.id, _operation)));
    });
  }

  void _lookAway() {
    _looking?.cancel();
    _looking = null;
    _lookedAt = null;
  }

  Future<bool> choose(int choice) async {
    final line = _line;
    if (line == null) return true;
    final before = _chosen;
    final now = _chosen = before == choice ? null : choice;
    notifyListeners();
    final sent = await _send(() => source.answer(book, line.id, now));
    if (!sent && !_closed && _chosen == now) {
      _chosen = before;
      notifyListeners();
    }
    return sent;
  }

  Future<bool> stop({required bool on}) async {
    _stopped = on;
    notifyListeners();
    final sent = await _send(() => source.keepAsking(on: !on));
    if (!sent && !_closed && _stopped == on) {
      _stopped = !on;
      notifyListeners();
    }
    return sent;
  }

  Future<bool> _send(Future<void> Function() work) {
    final sent = _sending.then((_) async {
      try {
        await work();
        return true;
      } on ApiFailure catch (failure) {
        if (failure.status != 404) return false;
        _drop();
        return true;
      } on Object catch (_) {
        return false;
      }
    });
    _sending = sent;
    return sent;
  }

  @override
  void dispose() {
    _closed = true;
    if (_open[r] == this) _open[r] = null;
    _looking?.cancel();
    visit?.removeListener(_visited);
    super.dispose();
  }
}
