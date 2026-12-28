import 'package:uuid/uuid.dart';

import '../../domain/waiting_writes.dart';
import '../api.dart';
import 'replay.dart';
import 'storage.dart';

typedef SubmitGrade =
    Future<Json> Function(Json review, bool recalled, {String? operation});

class CardQueue extends Replay {
  CardQueue(QueueStore store, String owner, this.submit) {
    storage = StoredQueue(
      store,
      'cards.waiting.$owner',
      _valid,
      removed: _handled,
    );
  }
  final SubmitGrade submit;
  final _seen = <String, int>{};
  int conflicts = 0;
  @override
  QueueTrouble get unstored => QueueTrouble.cardsWaiting;
  @override
  bool get pending => storage.items.isNotEmpty;
  static bool _valid(Json g) =>
      g['reviewId'] is String &&
      g['revision'] is int &&
      g['operationId'] is String &&
      g['recalled'] is bool;
  void _handled(Json grade) {
    final id = grade['reviewId'] as String;
    final revision = grade['revision'] as int;
    if ((_seen[id] ?? -1) < revision) _seen[id] = revision;
  }

  bool available(Json review) =>
      review['due'] == true &&
      (_seen[review['id']] ?? -1) < (review['revision'] as int) &&
      !_present(storage.items, review);
  bool _present(List<Json> grades, Json review) => grades.any(
    (v) => v['reviewId'] == review['id'] && v['revision'] == review['revision'],
  );
  Future<bool> record(Json review, bool recalled) async {
    final saved = await storage.update((current) {
      if (!active ||
          !available(review) ||
          _present(current, review) ||
          current.length >= 500) {
        return false;
      }
      current.add({
        'reviewId': review['id'],
        'revision': review['revision'],
        'recalled': recalled,
        'operationId': const Uuid().v4(),
      });
      return true;
    });
    changes();
    sync();
    return saved;
  }

  @override
  Future<void> send() async {
    final passed = <Object?>{};
    while (active) {
      final next = await storage.update(
        (v) => v.where((op) => !passed.contains(op['reviewId'])).firstOrNull,
      );
      if (!active || next == null) break;
      bool rejected = false;
      try {
        final reply = await submit(
          {'id': next['reviewId'], 'revision': next['revision']},
          next['recalled'] as bool,
          operation: next['operationId'] as String,
        );
        if (reply['id'] != next['reviewId'] ||
            (reply['revision'] as int) <= (next['revision'] as int)) {
          break;
        }
      } on ApiFailure catch (e) {
        if (!const {
          'note_not_found',
          'card_review_changed',
          'operation_reused',
          'invalid_card_grade',
        }.contains(e.code)) {
          put(e);
          if (holdsForAll(e)) break;
          passed.add(next['reviewId']);
          continue;
        }
        rejected = true;
      } on Object catch (_) {
        break;
      }
      if (!active) break;
      final removed = await storage.update((current) {
        final i = current.indexWhere((item) => same.equals(item, next));
        if (!active || i < 0) return false;
        current.removeAt(i);
        return true;
      });
      if (!active) break;
      _handled(next);
      if (removed && rejected) {
        conflicts++;
        notice?.call((trouble: QueueTrouble.cardChanged, count: 1));
      }
      changes();
    }
  }
}
