import 'dart:async';

import 'package:cupertino_ui/cupertino_ui.dart' show CupertinoActivityIndicator;
import 'package:material_ui/material_ui.dart';

import '../../data/model_usage.dart';
import '../../data/task_feed.dart';
import '../../domain/activity.dart';
import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../asking_page.dart';
import '../components.dart';
import '../connections/activity.dart' show ago;
import '../i18n/language.dart';
import '../library_session.dart';
import '../market/parts.dart' show MarketCapsule, largeText;
import '../settings/heading.dart';
import '../settings/phone_rows.dart';
import 'accounts.dart';
import 'activity_review.dart';
import 'activity_words.dart';
import 'recent_activity.dart';

class PhoneActivityPage extends StatefulWidget {
  const PhoneActivityPage(this.session, {super.key});
  final LibrarySession session;

  @override
  State<PhoneActivityPage> createState() => _PhoneActivityPageState();
}

class _PhoneActivityPageState extends State<PhoneActivityPage> {
  late final TaskFeed? feed = widget.session.activity;
  Timer? clock;
  String? stopping;

  @override
  void initState() {
    super.initState();
    feed?.addListener(changed);
    tick();
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) feed?.markSeen();
    });
  }

  @override
  void dispose() {
    clock?.cancel();
    feed?.removeListener(changed);
    super.dispose();
  }

  void changed() {
    if (!mounted) return;
    setState(tick);
    if (ModalRoute.isCurrentOf(context) != false) feed?.markSeen();
  }

  void tick() {
    if (feed == null || feed!.activity.badge == 0) {
      clock?.cancel();
      clock = null;
    } else {
      clock ??= Timer.periodic(const Duration(seconds: 1), (_) {
        if (mounted) setState(() {});
      });
    }
  }

  Future<void> stop(ActivityJob job) async {
    if (stopping != null) return;
    setState(() => stopping = job.id);
    try {
      await feed!.cancelTask(job.id);
    } on Object catch (_) {
      if (mounted) toast(context, context.words.aiStopFailed);
    } finally {
      if (mounted) setState(() => stopping = null);
    }
  }

  Future<void> fix(ActivityJob job) async {
    try {
      await reviewJob(context, widget.session, job);
    } on Object catch (error) {
      if (mounted) toast(context, humanError(error));
    }
  }

  Future<void> read(String thread) => showPage<void>(
    context,
    savedChatPage(context, widget.session, thread),
    location: ReaderLocation(['chats', thread]),
    overAll: true,
  );

  Widget row(ActivityJob job, int now, {bool asks = false}) {
    final words = context.words;
    final live = job.status == 'running' || job.status == 'queued';
    final action = job.action(false);
    final thread = job.thread;
    final large = largeText(context);
    final act = asks
        ? MarketCapsule(
            words.aiReview,
            () => unawaited(fix(job)),
            about: job.title(words),
          )
        : live && action != null
        ? MarketCapsule(
            stopping == job.id ? words.aiStopping : action.label(words),
            stopping == null ? () => unawaited(stop(job)) : null,
            about: job.title(words),
          )
        : null;
    return PhoneRow(
      job.title(words),
      key: ValueKey(job.id),
      leading: large ? null : _Mark(job),
      subtitle: job.status == 'done'
          ? job.ended(words, ago(words, job.finished! ~/ 1000))
          : job.detail(words, now),
      trailing: large ? null : act,
      below: large ? act : null,
      disclosure: !asks && !live,
      onTap: thread == null
          ? asks
                ? () => unawaited(fix(job))
                : null
          : () => unawaited(read(thread)),
    );
  }

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final list = feed?.activity;
    final now = DateTime.now().millisecondsSinceEpoch;
    final api = widget.session.api;
    Widget group(String title, List<ActivityJob> jobs, {bool asks = false}) =>
        PhoneGroup(
          [for (final job in jobs) row(job, now, asks: asks)],
          title: title,
          indent: largeText(context) ? 20 : 58,
        );
    final settled = list?.settled ?? const <ActivityJob>[];
    return PhoneSettingsPage(words.phoneAiActivity, [
      if (list != null) ...[
        if (list.waitingForReader.isNotEmpty)
          group(
            words.phoneAiActivityNeedsYou,
            list.waitingForReader,
            asks: true,
          ),
        if (list.running.isNotEmpty)
          group(words.aiSectionRunning, list.running),
        if (list.waiting.isNotEmpty)
          group(words.aiSectionWaiting, list.waiting),
        if (settled.isNotEmpty) group(words.aiGroupEarlier, settled),
      ],
      if (list == null || list.quiet)
        Padding(
          padding: const EdgeInsets.fromLTRB(28, 28, 28, 44),
          child: Column(
            spacing: 6,
            children: [
              text(
                words.phoneAiActivityEmptyTitle,
                20,
                weight: FontWeight.w600,
                align: TextAlign.center,
              ),
              text(
                words.phoneAiActivityEmpty,
                15,
                color: muted,
                height: 1.35,
                align: TextAlign.center,
              ),
            ],
          ),
        ),
      if (list != null)
        PhoneGroup([
          PhoneRow(
            words.phoneAiRequests,
            onTap: () => unawaited(
              openPreference<void>(
                context,
                RecentActivity(ModelUsage(api, widget.session.reader.id)),
              ),
            ),
          ),
          PhoneRow(
            words.phoneAiAccounts,
            onTap: () => unawaited(
              openPreference<void>(
                context,
                IntelligenceAccounts(widget.session),
              ),
            ),
          ),
        ]),
    ]);
  }
}

class _Mark extends StatelessWidget {
  const _Mark(this.job);
  final ActivityJob job;

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    return ExcludeSemantics(
      child: SizedBox.square(
        dimension: 24,
        child: job.status == 'running'
            ? const CupertinoActivityIndicator()
            : WpGlyph(
                switch (job.status) {
                  'queued' => Icons.hourglass_empty,
                  'done' => Icons.check,
                  'stopped' => Icons.stop_outlined,
                  'refused' => Icons.lock_outline,
                  _ => Icons.error_outline,
                },
                size: 22,
                color: job.fix == null ? tones.secondary : tones.accent,
              ),
      ),
    );
  }
}
