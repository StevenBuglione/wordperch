import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/task_feed.dart';
import '../../domain/activity.dart';
import '../../kit.dart';
import '../../ui/spoken_barrier.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../i18n/language.dart';
import 'activity_words.dart';

typedef JobDestination = ({ActivityJob? job, JobAction? action});

Future<JobDestination?> showActivity(
  BuildContext context,
  TaskFeed feed,
) async {
  final d = displayOf(context);
  feed.markSeen();
  try {
    if (d.mobile) {
      return await showPanel<JobDestination>(context, ActivityPanel(feed));
    }
    return await showSpokenDialog<JobDestination>(
      context: context,
      barrierColor: d.couch
          ? Colors.black54
          : Colors.black.withValues(alpha: .18),
      builder: (c) => SafeArea(
        child: Align(
          alignment: d.couch ? Alignment.centerRight : Alignment.topRight,
          child: Padding(
            padding: d.couch
                ? EdgeInsets.zero
                : const EdgeInsets.fromLTRB(24, 64, 24, 32),
            child: Material(
              color: Tones.of(c).raised,
              clipBehavior: Clip.antiAlias,
              borderRadius: d.couch
                  ? const BorderRadius.horizontal(left: Radius.circular(32))
                  : BorderRadius.circular(26),
              child: SizedBox(
                width: d.couch ? 760 : 460,
                height: d.couch ? double.infinity : null,
                child: SingleChildScrollView(
                  padding: EdgeInsets.all(d.couch ? 40 : 20),
                  child: ActivityPanel(feed),
                ),
              ),
            ),
          ),
        ),
      ),
    );
  } finally {
    feed.markSeen();
  }
}

class ActivityPanel extends StatefulWidget {
  const ActivityPanel(this.feed, {super.key});
  final TaskFeed feed;
  @override
  State<ActivityPanel> createState() => _ActivityPanelState();
}

class _ActivityPanelState extends State<ActivityPanel> {
  Timer? clock;
  String? busy;
  Retold? noteSaid;
  String? get note => noteSaid?.call(shownWords);
  @override
  void initState() {
    super.initState();
    widget.feed.addListener(changed);
    tick();
  }

  void changed() {
    if (mounted) setState(tick);
  }

  void tick() {
    final rows = widget.feed.activity;
    if (rows.running.isEmpty && rows.waiting.isEmpty) {
      clock?.cancel();
      clock = null;
    } else {
      clock ??= Timer.periodic(const Duration(seconds: 1), (_) => changed());
    }
  }

  @override
  void dispose() {
    clock?.cancel();
    widget.feed.removeListener(changed);
    super.dispose();
  }

  Future<void> act(ActivityJob job, JobAction action) async {
    if (busy != null) return;
    if (action == JobAction.review || action == JobAction.open) {
      Navigator.pop<JobDestination>(context, (job: job, action: action));
      return;
    }
    setState(() {
      busy = job.id;
      noteSaid = null;
    });
    final again = action == JobAction.retry;
    try {
      await (again ? widget.feed.retryTask : widget.feed.cancelTask)(job.id);
    } on Object catch (_) {
      noteSaid = (words) => again ? words.aiRetryFailed : words.aiStopFailed;
    } finally {
      if (mounted) setState(() => busy = null);
    }
  }

  @override
  Widget build(BuildContext context) {
    final tv = displayOf(context).couch || widget.feed.remote.api.isDisplay;
    final rows = widget.feed.activity;
    final sections = rows.groups;
    final first = sections.values
        .expand((v) => v)
        .where((job) => job.action(!tv) != null)
        .firstOrNull
        ?.id;
    final now = DateTime.now().millisecondsSinceEpoch;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: tv ? 14 : 8,
      children: [
        Row(
          children: [
            Expanded(
              child: Semantics(
                header: true,
                child: text(
                  context.words.aiActivityTitle,
                  tv ? 34 : 23,
                  bold: true,
                  phone: PhoneText.heading,
                ),
              ),
            ),
            IconButton(
              tooltip: context.words.clientCloseActivity,
              autofocus: tv && first == null,
              onPressed: () => Navigator.pop(context),
              icon: const WpGlyph(Icons.close),
            ),
          ],
        ),
        if (rows.summary(context.words) case final message?)
          text(message, tv ? 24 : 15, color: muted),
        if (note != null)
          Semantics(liveRegion: true, child: text(note!, tv ? 24 : 15)),
        if (sections.isEmpty)
          text(context.words.aiActivityEmpty, tv ? 24 : 15, color: muted),
        for (final entry in sections.entries) ...[
          Semantics(
            header: true,
            child: text(
              entry.key.label(context.words),
              tv ? 22 : 14,
              bold: true,
              color: muted,
              phone: PhoneText.second,
            ),
          ),
          for (final job in entry.value)
            _JobTile(
              job,
              now,
              tv: tv,
              busy: busy == job.id,
              first: tv && job.id == first,
              act: act,
              key: ValueKey(job.id),
            ),
        ],
        if (!tv)
          ListTile(
            contentPadding: EdgeInsets.zero,
            title: Text(context.words.aiUsageLink),
            trailing: const WpGlyph(Icons.chevron_right),
            onTap: () => Navigator.pop<JobDestination>(context, (
              job: null,
              action: JobAction.review,
            )),
          ),
      ],
    );
  }
}

class _JobTile extends StatelessWidget {
  const _JobTile(
    this.job,
    this.now, {
    required this.first,
    required this.tv,
    required this.busy,
    required this.act,
    super.key,
  });
  final ActivityJob job;
  final int now;
  final bool first, tv, busy;
  final void Function(ActivityJob, JobAction) act;
  @override
  Widget build(BuildContext context) {
    final action = job.action(!tv);
    final size = tv ? 26.0 : 20.0;
    final tint = switch (job.status) {
      'failed' => Theme.of(context).colorScheme.error,
      'queued' || 'refused' => Tones.of(context).accent,
      _ => Tones.of(context).secondary,
    };
    return Semantics(
      container: true,
      explicitChildNodes: true,
      child: Padding(
        padding: EdgeInsets.symmetric(vertical: tv ? 10 : 6),
        child: Row(
          spacing: tv ? 20 : 10,
          children: [
            Expanded(
              child: MergeSemantics(
                child: Row(
                  spacing: tv ? 20 : 10,
                  children: [
                    ExcludeSemantics(
                      child: CircleAvatar(
                        radius: tv ? 28 : 19,
                        backgroundColor: Tones.of(context).surface(context),
                        child: job.status == 'running'
                            ? SizedBox.square(
                                dimension: size,
                                child: CircularProgressIndicator(
                                  strokeWidth: 2,
                                  color: tint,
                                ),
                              )
                            : WpGlyph(
                                switch (job.status) {
                                  'queued' => Icons.hourglass_empty,
                                  'done' => Icons.check,
                                  'stopped' => Icons.stop_outlined,
                                  'refused' => Icons.lock_outline,
                                  _ => Icons.error_outline,
                                },
                                color: tint,
                                size: size,
                              ),
                      ),
                    ),
                    Expanded(
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          text(
                            job.title(context.words),
                            tv ? 28 : 17,
                            bold: true,
                            lines: 2,
                          ),
                          text(
                            job.detail(context.words, now),
                            tv ? 22 : 14,
                            color: tint,
                            phone: PhoneText.second,
                          ),
                        ],
                      ),
                    ),
                  ],
                ),
              ),
            ),
            if (action != null)
              OutlinedButton(
                autofocus: first,
                onPressed: busy ? null : () => act(job, action),
                child: Text(
                  busy && action != JobAction.retry
                      ? context.words.aiStopping
                      : action.label(context.words),
                  style: TextStyle(fontSize: tv ? 22 : 15),
                ),
              ),
          ],
        ),
      ),
    );
  }
}
