import 'package:material_ui/material_ui.dart';

import '../i18n/language.dart';
import 'agent_downloads.dart';
import 'card.dart';
import 'common.dart';

class ContainerStatus extends StatelessWidget {
  const ContainerStatus(this.api, {super.key});
  final Api api;
  String imageLabel(Json image) {
    final hash = (image['digest'] as String).replaceFirst('sha256:', '');
    return [
      image['version'],
      image['revision'],
      'sha256:${hash.substring(0, hash.length.clamp(0, 12))}',
      image['verified'] == true ? 'Verified' : 'Unverified',
    ].nonNulls.join(' · ');
  }

  @override
  Widget build(
    BuildContext context,
  ) => OwnerSection(api, Operation.adminAgentRuntime, (c, data, page) {
    final engine = data['engine'] as Json?;
    final all = items(data, 'harnesses');
    final runs = [
      for (final h in all)
        for (final j in items(h, 'runs')) {...j, 'program': h['label']},
    ]..sort((a, b) => (b['startedAt'] as int).compareTo(a['startedAt'] as int));
    final refusals =
        [
          for (final p in items(data, 'egress'))
            for (final attempt in items(p, 'refusals'))
              {...attempt, 'program': p['label']},
        ]..sort(
          (a, b) =>
              (b['at'] as String? ?? '').compareTo(a['at'] as String? ?? ''),
        );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (engine != null || data['unavailable'] != null || all.isNotEmpty)
          section(
            context.words.adminAgentPrograms,
            engine == null
                ? data['unavailable'] as String?
                : [
                    engine['kind'],
                    engine['version'],
                    if (engine['rootless'] == true) 'Rootless',
                    if (engine['virtualMachine'] == true) 'Virtual machine',
                    'Updates · ${data['updates']}',
                  ].join(' · '),
          ),
        if (data['warning'] case final String warning) Text(warning),
        for (final h in all)
          panel([
            text(h['label'] as String, 17, bold: true),
            Text([h['state'], h['installed'] ?? h['version']].join(' · ')),
            if (h['lastCheck'] case final Json check)
              Text(
                [
                  dateAt(context, check['at'] as int?),
                  check['outcome'],
                  ...check['reasons'] as List? ?? <String>[],
                ].nonNulls.join(' · '),
              ),
            if (h['image'] case final Json image)
              SelectableText(imageLabel(image)),
            if (h['previous'] case final Json previous) ...[
              SelectableText('Previous · ${imageLabel(previous)}'),
              actions([
                TextButton(
                  onPressed: previous['verified'] == true
                      ? () => page.send(
                          Operation.adminRollBackAgentImage,
                          path: {'program': h['id'] as String},
                        )
                      : null,
                  child: Text(context.words.adminRollBack),
                ),
              ]),
            ],
          ]),
        if (data['recipes'] case final Json recipes)
          AgentDownloads(recipes, page),
        if (runs.isNotEmpty) section(context.words.adminColumnRecentRuns),
        for (final run in runs.take(6))
          panel([
            CardHeading('${run['program']} · ${run['kind']}', [
              [
                dateAt(context, run['startedAt'] as int?),
                run['outcome'],
                run['reason'],
                if (run['seconds'] != null) '${run['seconds']}s',
              ].nonNulls.join(' · '),
            ]),
          ]),
        for (final proxy in items(data, 'egress'))
          panel([
            text('${proxy['label']} · ${proxy['state']}', 17, bold: true),
            Text(
              proxy['openWeb'] == true
                  ? context.words.clientOpenWeb
                  : listText(proxy['hosts']),
            ),
            Text(
              '${proxy['admitted']} allowed · ${proxy['refused']} refused · ${proxy['restarts']} restarts',
            ),
            if (proxy['problem'] case final String problem) Text(problem),
          ]),
        if (refusals.isNotEmpty) section(context.words.clientRecentRefusals),
        for (final refusal in refusals.take(6))
          Text(
            [
              refusal['program'],
              refusal['at'],
              refusal['method'],
              (refusal['host'] as String? ?? 'Unknown site') +
                  (refusal['port'] == null || refusal['port'] == '443'
                      ? ''
                      : ':${refusal['port']}'),
              refusal['reason'],
            ].nonNulls.join(' · '),
          ),
      ],
    );
  });
}
