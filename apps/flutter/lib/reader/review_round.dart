import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:uuid/uuid.dart';

import '../data/api.dart';
import '../data/notebook.dart';
import '../data/offline/storage.dart';
import '../domain/study_entry.dart';

enum GradeTrouble { unsaved, changed, refused }

class ReviewRound extends ChangeNotifier {
  ReviewRound(this.notebook, this.cards)
    : conflicts = notebook.reviews?.conflicts ?? 0 {
    _updates = notebook.reviews?.events.listen((_) => _changed());
    _skip();
  }
  final Notebook notebook;
  final List<Json> cards;
  final int conflicts;
  StreamSubscription<void>? _updates;
  bool _closed = false;

  int at = 0;
  bool revealed = false, saving = false;
  ({bool recalled, String id})? pending;
  Object? error;

  bool get over => at >= cards.length;
  Json get card => cards[at];
  Json get _review => card['review'] as Json;
  StudyEntry get entry => StudyEntry.parse(card['body'] as String);
  int get days => switch (_review['streak']) {
    0 => 1,
    1 => 3,
    2 => 7,
    3 => 14,
    _ => 30,
  };

  void _skip() {
    final queue = notebook.reviews;
    if (queue == null) return;
    while (at < cards.length && !queue.available(_review)) {
      at++;
      revealed = false;
      pending = null;
    }
  }

  void _changed() {
    if (_closed) return;
    _skip();
    notifyListeners();
  }

  void reveal() {
    revealed = true;
    notifyListeners();
  }

  void _busy(bool now) {
    saving = now;
    if (!_closed) notifyListeners();
  }

  Future<GradeTrouble?> grade(bool recalled) async {
    if (saving || over) return null;
    error = null;
    _busy(true);
    try {
      final queue = notebook.reviews;
      if (queue != null) {
        final review = _review;
        final saved = await queue.record(review, recalled);
        return !saved && queue.available(review) ? GradeTrouble.unsaved : null;
      }
      final request = pending ??= (recalled: recalled, id: const Uuid().v4());
      await notebook.grade(_review, request.recalled, operation: request.id);
      at++;
      revealed = false;
      pending = null;
      return null;
    } on StorageFailure catch (_) {
      return GradeTrouble.unsaved;
    } on Object catch (failure) {
      error = failure;
      return failure is ApiFailure &&
              (failure.status == 404 || failure.status == 409)
          ? GradeTrouble.changed
          : GradeTrouble.refused;
    } finally {
      _busy(false);
    }
  }

  @override
  void dispose() {
    _closed = true;
    unawaited(_updates?.cancel());
    super.dispose();
  }
}
