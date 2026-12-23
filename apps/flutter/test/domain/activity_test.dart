import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/activity.dart';
import 'package:wordperch_playground/domain/wire_values.dart';

Json tidying(
  String id,
  String status,
  int at, {
  bool retryable = false,
  String book = 'tide',
}) => {
  'id': id,
  'kind': 'tidy',
  'status': status,
  'origin': 'reader',
  'title': 'Tidy notes on The Tide',
  'book': book,
  'startedAt': at,
  'finishedAt': status == 'running' ? null : at + 1000,
  'cancellable': status == 'running',
  'retryable': retryable,
  'problem': status == 'failed' ? 'notebook_answer_unusable' : null,
  'error': status == 'failed'
      ? {'code': 'notebook_answer_unusable', 'message': 'Nothing was added.'}
      : null,
};

void main() {
  test('a failed tidying says why and offers to try again', () {
    final job = ActivityList([
      tidying('a', 'failed', 1, retryable: true),
    ], 0).earlier.single;
    expect(job.detail(5000), 'Nothing was added.');
    expect(job.action(true), JobAction.retry);
    expect(job.action(false), isNull);
  });

  test('a newer try takes the failed one’s place, per book', () {
    final list = ActivityList([
      tidying('a', 'failed', 1, retryable: true),
      tidying('b', 'running', 2),
      tidying('c', 'failed', 1, retryable: true, book: 'harbour'),
    ], 0);
    expect(list.running.single.id, 'b');
    expect(list.earlier.single.id, 'c');
  });
}
