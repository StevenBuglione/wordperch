import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/activity.dart';
import 'package:wordperch_playground/domain/wire_values.dart';

Json job(
  String id,
  String status, {
  int started = 10,
  int? finished,
  String? thread,
  String? problem,
  String? account,
  String origin = 'reader',
}) => {
  'id': id,
  'status': status,
  'origin': origin,
  'mode': 'ask',
  'startedAt': started,
  'finishedAt': finished,
  'thread': thread,
  'problem': problem,
  if (account != null)
    'provider': {'id': 'account:$account', 'label': 'Sample AI'},
};

List<String> ids(Iterable<ActivityJob> jobs) => [for (final j in jobs) j.id];

void main() {
  final refused = job(
    'refused',
    'refused',
    finished: 20,
    thread: 'chat',
    problem: 'remote_provider_consent_required',
    account: 'sample',
  );

  test('work that ended well never asks for the reader', () {
    final list = ActivityList([
      job('done', 'done', finished: 20),
      job('stopped', 'stopped', finished: 21),
      job('busy', 'refused', finished: 22, problem: 'openrouter_free_busy'),
      job('running', 'running'),
    ], 0);
    expect(list.attention, 0);
    expect(list.waitingForReader, isEmpty);
    expect(ids(list.settled), ['busy', 'stopped', 'done']);
  });

  test('a refusal the reader can fix asks once and stays findable', () {
    final fresh = ActivityList([refused], 0);
    expect(fresh.attention, 1);
    expect(fresh.latest, 20);
    final opened = ActivityList([refused], fresh.latest);
    expect(opened.attention, 0);
    expect(ids(opened.waitingForReader), ['refused']);
    expect(opened.settled, isEmpty);
  });

  test('a signed-out account asks for the reader', () {
    final list = ActivityList([
      job(
        'out',
        'failed',
        finished: 20,
        problem: 'sample_signed_out',
        account: 'sample',
      ),
    ], 0);
    expect(list.attention, 1);
    expect(list.waitingForReader.single.fix, JobFix.account);
  });

  test('a later answer in the same chat settles the refusal', () {
    final answer = job(
      'answer',
      'done',
      started: 30,
      finished: 40,
      thread: 'chat',
    );
    final list = ActivityList([refused, answer], 0);
    expect(list.attention, 0);
    expect(ids(list.settled), ['answer', 'refused']);
    final elsewhere = {...answer, 'thread': 'another'};
    expect(ActivityList([refused, elsewhere], 0).attention, 1);
    final before = {...answer, 'startedAt': 5};
    expect(ActivityList([refused, before], 0).attention, 1);
  });

  test('a model preview never raises a badge', () {
    final list = ActivityList([
      {...refused, 'origin': 'preview'},
    ], 0);
    expect(list.attention, 0);
    expect(list.waitingForReader, isEmpty);
  });
}
