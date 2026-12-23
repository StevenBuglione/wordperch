import 'package:material_ui/material_ui.dart';

import '../i18n/language.dart';
import 'backups.dart';
import 'card.dart';
import 'common.dart';
import 'phone_style.dart';

bool _open(Json row) => !['done', 'failed', 'cancelled'].contains(row['state']);

class OwnerJobs extends StatelessWidget {
  const OwnerJobs(this.api, {super.key});
  final Api api;
  @override
  Widget build(BuildContext context) => OwnerSection(api, Operation.adminJobs, (
    c,
    value,
    page,
  ) {
    final jobs = items(value, 'jobs');
    final backing = jobs.any((j) => j['kind'] == 'backup' && _open(j));
    final groups = {
      'Needs attention': jobs.where((j) => j['state'] == 'failed'),
      'Running and waiting': jobs.where(_open),
      'Finished': jobs.where((j) => ['done', 'cancelled'].contains(j['state'])),
    };
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (!displayOf(context).mobile)
          if (displayOf(context).readerChrome)
            OwnerAction(
              context.words.backupsTitle,
              Icons.download_outlined,
              () async {
                await BackupsPage.open(context, api);
                await page.reload();
              },
            )
          else
            OwnerAction(
              backing
                  ? context.words.adminBackupQueued
                  : context.words.adminBackUpNow,
              Icons.download_outlined,
              backing || page.busy
                  ? null
                  : () => page.send(Operation.startBackupJob),
            ),
        for (final group in groups.entries)
          if (group.value.isNotEmpty || group.key == 'Running and waiting') ...[
            section(group.key),
            if (group.value.isEmpty)
              empty(context.words.clientNothingIsRunning),
            for (final job in group.value) _Job(job, page),
          ],
      ],
    );
  }, poll: const Duration(seconds: 3));
}

class _Job extends StatelessWidget {
  const _Job(this.job, this.page);
  final Json job;
  final OwnerSectionState page;
  @override
  Widget build(BuildContext context) {
    final count = job['done'] as int? ?? 0, total = job['total'] as int? ?? 0;
    final state = job['state'] as String? ?? '';
    return panel([
      CardHeading(job['title'] as String, [
        [
          job['reader'] as String?,
          switch (state) {
            'done' => 'Finished',
            'queued' || 'waiting' => 'Waiting',
            '' => null,
            _ => state[0].toUpperCase() + state.substring(1),
          },
          dateAt(
            context,
            (job['finishedAt'] ?? job['startedAt'] ?? job['createdAt']) as int?,
          ),
        ].nonNulls.join(' · '),
      ]),
      if (_open(job) && total > 0) ...[
        gap(10),
        LinearProgressIndicator(value: (count / total).clamp(0.0, 1.0)),
        gap(6),
        Text('$count of $total'),
      ],
      if (job['etaSeconds'] case final int seconds)
        Text('About $seconds seconds left'),
      if (job['state'] == 'failed' && job['advice'] != null)
        Text(job['advice'] as String),
      actions([
        for (final name in (job['actions'] as List? ?? []).cast<String>())
          if (name.isNotEmpty)
            TextButton(
              onPressed: () => page.send(
                Operation.controlJob,
                path: {'id': job['id'] as String, 'action': name},
              ),
              child: Text(name[0].toUpperCase() + name.substring(1)),
            ),
      ]),
    ]);
  }
}
