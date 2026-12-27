import 'package:material_ui/material_ui.dart';

import '../i18n/language.dart';
import 'common.dart';
import 'jobs.dart';

class MetadataJobs extends StatelessWidget {
  const MetadataJobs(this.api, {super.key});
  final Api api;
  @override
  Widget build(BuildContext context) => OwnerSection(
    api,
    Operation.getAdminMetadataJobs,
    (c, data, page) {
      final jobs = items(data, 'jobs');
      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          section(
            context.words.clientPreparationJobs,
            context.words.adminPrepareCounts(
              data['running'] ?? 0,
              data['queued'] ?? 0,
              data['failed'] ?? 0,
            ),
          ),
          if (jobs.isEmpty) empty(context.words.clientNoJobsYet),
          for (final job in jobs)
            panel([
              text(job['title'] as String, 17, bold: true),
              Text(
                [
                  job['visibility'] == 'shared'
                      ? context.words.adminJobAllReaders
                      : job['reader'],
                  jobState(context.words, job['state'] as String? ?? ''),
                  context.words.adminJobAmount(
                    job['completedStages'] ?? 0,
                    job['totalStages'] ?? 1,
                  ),
                  job['reason'],
                  dateAt(context, job['createdAt'] as int?),
                ].nonNulls.join(' · '),
              ),
              actions([
                if (['queued', 'running'].contains(job['state']))
                  TextButton(
                    onPressed: () => page.send(
                      Operation.postAdminMetadataJobsIdCancel,
                      id: job['id'] as String,
                    ),
                    child: Text(context.words.commonCancel),
                  )
                else if ([
                  'failed',
                  'blocked',
                  'partial',
                  'cancelled',
                ].contains(job['state']))
                  TextButton(
                    onPressed: () => page.send(
                      Operation.postAdminMetadataJobsIdRetry,
                      id: job['id'] as String,
                    ),
                    child: Text(context.words.adminRetry),
                  ),
              ]),
            ]),
        ],
      );
    },
    poll: const Duration(seconds: 4),
    pollWhile: (data) =>
        (data['running'] as int? ?? 0) > 0 || (data['queued'] as int? ?? 0) > 0,
  );
}
