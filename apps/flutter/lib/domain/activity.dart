import 'task_state.dart';
import 'wire_values.dart';

enum JobAction { stop, cancel, open, review, retry }

enum JobGroup { running, waiting, earlier }

enum JobFix { terms, consent, account, book, settings }

class ActivityList {
  ActivityList(Iterable<Json> tasks, int seen) {
    for (final row in tasks) {
      final job = ActivityJob(row);
      final own = !job.preview;
      if (job.status == 'running') {
        running.add(job);
        if (own) active++;
      } else if (job.status == 'queued') {
        waiting.add(job);
        if (own) queued++;
      } else {
        earlier.add(job);
        if (own && (job.finished ?? 0) > seen) finished = true;
        if ((job.finished ?? 0) > latest) latest = job.finished!;
      }
    }
    earlier.sort(
      (a, b) => (b.finished ?? b.started).compareTo(a.finished ?? a.started),
    );
    final all = [...running, ...waiting, ...earlier];
    earlier.removeWhere(
      (job) =>
          job.canRetry &&
          all.any(
            (other) =>
                other.tidying &&
                other.book == job.book &&
                other.started > job.started,
          ),
    );
    for (final job in earlier) {
      if (job.fix == null || job.preview || _answeredSince(job)) continue;
      waitingForReader.add(job);
      if ((job.finished ?? 0) > seen) attention++;
    }
  }

  bool _answeredSince(ActivityJob job) =>
      job.thread != null &&
      earlier.any(
        (later) =>
            later.status == 'done' &&
            later.thread == job.thread &&
            later.started > job.started,
      );

  final waitingForReader = <ActivityJob>[];
  List<ActivityJob> get settled => [
    for (final job in earlier)
      if (!waitingForReader.contains(job)) job,
  ];
  final List<ActivityJob> running = [], waiting = [], earlier = [];
  int active = 0, queued = 0, attention = 0, latest = 0;
  bool finished = false;
  int get badge => active + queued;
  bool get quiet => running.isEmpty && waiting.isEmpty && earlier.isEmpty;
  bool get visible => badge > 0 || finished;
  Map<JobGroup, List<ActivityJob>> get groups => {
    if (running.isNotEmpty) JobGroup.running: running,
    if (waiting.isNotEmpty) JobGroup.waiting: waiting,
    if (earlier.isNotEmpty) JobGroup.earlier: earlier,
  };
}

class ActivityJob {
  const ActivityJob(this.row);
  final Json row;
  String get id => row['id'] as String;
  String get status => row['status'] as String;
  int get started => row['startedAt'] as int;
  int? get finished => row['finishedAt'] as int?;
  String? get thread => row['thread'] as String?;
  String? get problem => row['problem'] as String?;
  String? get book => row['book'] as String?;
  Json? get provider => row['provider'] as Json?;
  bool get tidying => row['kind'] == 'tidy';
  bool get canRetry => tidying && row['retryable'] == true;
  bool get free => provider?['free'] == true;
  bool get preview => row['origin'] == 'preview';
  JobFix? get fix => switch (status) {
    'refused' => refusalFix,
    'failed' when problem?.endsWith('_signed_out') == true =>
      account == null ? JobFix.settings : JobFix.account,
    _ => null,
  };
  String? get ownTitle => row['title'] as String?;
  Object? get work => row['mode'] ?? row['kind'];
  String? get account {
    if (problem == 'openrouter_spend_limits_required') return 'openrouter';
    final id = provider?['id'] as String?;
    return id != null && id.startsWith('account:') ? id.substring(8) : null;
  }

  JobAction? action(bool personal) {
    if (taskRunning(row)) {
      return row['cancellable'] == true
          ? (status == 'running' ? JobAction.stop : JobAction.cancel)
          : null;
    }
    if (personal && status == 'refused' && refusalFix != null) {
      return JobAction.review;
    }
    if (personal && canRetry) return JobAction.retry;
    return thread == null ? null : JobAction.open;
  }

  JobFix? get refusalFix {
    JobFix unless(JobFix fix) => account == null ? JobFix.settings : fix;
    return switch (problem) {
      'openrouter_free_consent_required' => JobFix.terms,
      'openrouter_spend_limits_required' ||
      'remote_provider_consent_required' ||
      'intelligence_limit_spend' ||
      'openrouter_quota' => unless(JobFix.consent),
      'openrouter_signed_out' => unless(JobFix.account),
      'intelligence_book_private' ||
      'ai_book_private' ||
      'book_private_from_ai' => book == null ? null : JobFix.book,
      'intelligence_limit_daily' ||
      'intelligence_limit_monthly' ||
      'intelligence_account_required' ||
      'provider_not_found' => JobFix.settings,
      _ => null,
    };
  }
}
