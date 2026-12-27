import 'ai_problems.dart';
import 'task_state.dart';
import 'wire_values.dart';

enum JobAction {
  stop('Stop'),
  cancel('Cancel'),
  open('Open'),
  review('Review'),
  retry('Try again');

  const JobAction(this.label);
  final String label;
}

enum JobFix { terms, consent, account, book, settings }

typedef Refusal = ({String explanation, JobFix? fix});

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
  String get spoken {
    if (badge == 0) return 'AI tasks finished';
    final n = active == 0 ? queued : active;
    final tasks = '$n AI task${n == 1 ? '' : 's'}';
    return active == 0
        ? '$tasks waiting'
        : '$tasks running${queued == 0 ? '' : ', $queued waiting'}';
  }

  String? get summary {
    if (badge == 0) return null;
    final text = [
      if (active > 0) '$active running',
      if (queued > 0) '$queued waiting',
    ].join(', ');
    return waiting.any((j) => j.free)
        ? '$text. The free model answers one request at a time.'
        : '$text.';
  }

  Map<String, List<ActivityJob>> get groups => {
    if (running.isNotEmpty) 'Running': running,
    if (waiting.isNotEmpty) 'Waiting': waiting,
    if (earlier.isNotEmpty) 'Earlier': earlier,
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
    'refused' => refusal.fix,
    'failed' when problem?.endsWith('_signed_out') == true =>
      account == null ? JobFix.settings : JobFix.account,
    _ => null,
  };
  String get title => row['title'] as String? ?? feature;
  String get feature => switch (row['mode'] ?? row['kind']) {
    'ask' => 'Ask',
    'explain' => 'Explain',
    'recap' => 'Recap',
    'quiz' || 'study_prompt' || 'study' => 'Study',
    'compare' => 'Compare',
    'word' || 'words' => 'Words',
    'describe' || 'xray' => 'X-Ray',
    'talk' => 'Talk',
    'prepare_books' => 'Prepare books',
    'home_edition' => 'Home edition',
    'preview' => 'Preview',
    'tidy' => 'Notes',
    _ => 'AI',
  };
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
    if (personal && status == 'refused' && refusal.fix != null) {
      return JobAction.review;
    }
    if (personal && canRetry) return JobAction.retry;
    return thread == null ? null : JobAction.open;
  }

  String ended(String when) => [
    feature,
    ?(free ? 'free model' : provider?['model'] ?? provider?['label']),
    when,
  ].join(' · ');

  String detail(int now) {
    final seconds =
        ((finished ?? now) - started).clamp(0, 1125899906842624) ~/ 1000;
    final elapsed = seconds < 60 && !taskRunning(row)
        ? '$seconds s'
        : '${seconds ~/ 60}:${(seconds % 60).toString().padLeft(2, '0')}';
    final ahead = (row['queue'] as Map?)?['position'] as int? ?? 0;
    return switch (status) {
      'running' || 'done' => ended(elapsed),
      'queued' =>
        '$feature · waiting for ${free ? 'the free model' : 'its turn'}${ahead > 0 ? ', $ahead ahead' : ''}',
      'stopped' =>
        problem == 'server_restarted'
            ? 'Stopped when your server restarted'
            : 'Stopped by ${row['stoppedBy'] == 'owner' ? 'your server’s owner' : 'you'} · $elapsed',
      'refused' => refusal.explanation,
      _ =>
        (row['error'] as Map?)?['message'] as String? ?? failure(problem ?? ''),
    };
  }

  static String failure(String code) {
    if (code == 'server_restarted') return 'Stopped when your server restarted';
    if (code.endsWith('_busy')) return 'The model was busy. Nothing was sent';
    if (code.endsWith('_signed_out')) return 'The account was signed out';
    if (code.endsWith('_outcome_unknown')) {
      return 'Didn’t finish. Check your plan before retrying';
    }
    if (code.contains('timeout') || code.contains('timed_out')) {
      return 'The model didn’t answer in time';
    }
    return aiProblem(code) ?? 'Didn’t finish';
  }

  Refusal get refusal {
    final name = (provider?['label'] as String? ?? 'AI service').replaceFirst(
      RegExp('^Free · '),
      '',
    );
    final title = row['bookTitle'];
    const settings = 'Settings → AI accounts';
    final page = account == null ? settings : '$settings → $name';
    Refusal line(String why, [JobFix? fix]) => (explanation: why, fix: fix);
    Refusal approval(String why) =>
        line(why, account == null ? JobFix.settings : JobFix.consent);
    return switch (problem) {
      'openrouter_free_consent_required' => line(
        'Accept the free-models notice in $settings → OpenRouter',
        JobFix.terms,
      ),
      'openrouter_spend_limits_required' => approval(
        'Set a spending limit for your OpenRouter key in $settings → OpenRouter',
      ),
      'remote_provider_consent_required' => approval(
        'Approve sending your text with your $name key in $page',
      ),
      'intelligence_limit_spend' => approval(
        'This could pass today’s spending limit for your $name key. Raise it in $page',
      ),
      'openrouter_quota' => approval(
        'This could cost more than your limit for one request. Raise it in $page',
      ),
      'openrouter_signed_out' => line(
        'Add a new $name key in $page',
        account == null ? JobFix.settings : JobFix.account,
      ),
      'intelligence_book_private' ||
      'ai_book_private' ||
      'book_private_from_ai' => line(
        '${title == null ? 'This book' : '“$title”'} is private from AI. Change it in the book’s menu',
        book == null ? null : JobFix.book,
      ),
      'intelligence_limit_daily' => line(
        'You’ve reached today’s AI limit. See your usage in $settings',
        JobFix.settings,
      ),
      'intelligence_limit_monthly' => line(
        'You’ve reached this month’s AI limit. See your usage in $settings',
        JobFix.settings,
      ),
      'intelligence_account_required' => line(
        'The AI account you chose isn’t connected any more. Nothing was sent. Choose another in $settings',
        JobFix.settings,
      ),
      'provider_grant_required' => line(
        'Your AI settings changed while this was being answered. Send it again',
      ),
      'provider_not_found' => line(
        'The AI account you chose isn’t connected any more. Nothing was sent. Choose another in $settings',
        JobFix.settings,
      ),
      'provider_task_unsupported' => line(
        'This model can’t do that in WordPerch. Choose another model',
      ),
      'intelligence_confirmation_required' => line(
        'Confirm what this costs, then ask again',
      ),
      'study_prompt_consent_required' => line(
        'Allow study prompts for this book when you start the quiz',
      ),
      'intelligence_comparison_used' || 'intelligence_comparison_limit' => line(
        'You’ve used your comparisons for now',
      ),
      'openrouter_credit' => line(
        'Your OpenRouter key’s credit is used up. Raise it at openrouter.ai',
      ),
      'openrouter_account' => line(
        'OpenRouter won’t run this model with your key. Check its privacy settings at openrouter.ai',
      ),
      'openrouter_free_busy' ||
      'local_provider_busy' => line('The model was busy. Try again shortly'),
      'curator_grant_required' || 'study_schedule_grant_required' => line(
        'Your server’s owner hasn’t allowed this for you',
      ),
      'chapter_not_read' ||
      'reading_place_required' => line('Read a little of this book first'),
      null => line('Not sent'),
      final String code => line(
        (row['refusal'] as Map?)?['message'] as String? ??
            aiProblem(code) ??
            'Your server didn’t allow this. Nothing was sent',
      ),
    };
  }
}
