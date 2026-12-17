import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import 'package:flutter/material.dart';
import 'package:uuid/uuid.dart';
import '../../data/catalog.dart';
import '../../data/picker.dart'
    if (dart.library.js_interop) '../../data/web_picker.dart';
import 'common.dart';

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
            '${data['running'] ?? 0} running · ${data['queued'] ?? 0} queued · ${data['failed'] ?? 0} failed',
          ),
          if (jobs.isEmpty) Text(context.words.clientNoJobsYet),
          for (final job in jobs)
            panel([
              text(job['title'] as String, 17, bold: true),
              Text(
                [
                  job['visibility'] == 'shared' ? 'All readers' : job['reader'],
                  job['state'],
                  '${job['completedStages'] ?? 0} of ${job['totalStages'] ?? 1}',
                  job['reason'],
                  dateAt(job['createdAt'] as int?),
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

class PrepareTitles extends StatelessWidget {
  const PrepareTitles(this.api, this.reader, {super.key});
  final Api api;
  final bool reader;
  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      section(context.words.adminPrepareBooks),
      if (!reader)
        Text(context.words.clientSignInAsAReaderToPrepare)
      else
        OwnerSection(api, Operation.localProviderStatus, (_, status, _) {
          if (status['enabled'] != true || status['ready'] != true) {
            return Text('Local model unavailable. ${status['reason'] ?? ''}');
          }
          return _Prepare(api, status['canSchedule'] == true);
        }),
    ],
  );
}

const weekdays = [
  'Monday',
  'Tuesday',
  'Wednesday',
  'Thursday',
  'Friday',
  'Saturday',
  'Sunday',
];

class _Prepare extends StatefulWidget {
  const _Prepare(this.api, this.schedule);
  final Api api;
  final bool schedule;
  @override
  State<_Prepare> createState() => _PrepareState();
}

class _PrepareState extends State<_Prepare> {
  final query = TextEditingController();
  final selected = <String, String>{};
  final titles = <CatalogBook>[];
  String mode = 'now', time = '03:00', term = '';
  String? next, error;
  int day = 7;
  bool busy = false;
  late Future<List<Json>> schedules = listing();
  Future<List<Json>> listing() async =>
      (await widget.api.call(Operation.listMetadataSchedules)).objects;
  @override
  void initState() {
    super.initState();
    load(false);
  }

  @override
  void dispose() {
    query.dispose();
    super.dispose();
  }

  Future<void> run(Future<void> Function() work) async {
    if (busy) return;
    setState(() {
      busy = true;
      error = null;
    });
    try {
      await work();
    } catch (e) {
      error = humanError(e);
    }
    if (mounted) setState(() => busy = false);
  }

  Future<void> load(bool more) => run(() async {
    final search = more ? term : query.text.trim();
    final result = await Catalog(
      widget.api,
    ).page(query: search, cursor: more ? next : null, sort: 'title');
    if (!more) titles.clear();
    titles.addAll(result.books);
    term = search;
    next = result.cursor;
  });
  void prepare() => run(() async {
    if (selected.isEmpty || mode != 'now' && !widget.schedule) return;
    final now = mode == 'now';
    await widget.api.call(
      now ? Operation.createMetadataBatch : Operation.createMetadataSchedule,
      body: {
        'items': [
          for (final id in selected.keys) {'seriesId': id},
        ],
        'recipe': 'chapter_summary',
        'language': 'en',
        'visibility': 'private',
        'consent': true,
        if (now)
          'operationId': const Uuid().v4()
        else ...{
          'rule': mode,
          'localTime': time,
          'zoneId': localZone(),
          if (mode == 'weekly') 'dayOfWeek': day,
        },
      },
    );
    if (!mounted) return;
    selected.clear();
    if (!now) schedules = listing();
    toast(
      context,
      now
          ? context.words.clientPreparationStarted
          : context.words.clientPreparationScheduled,
    );
  });
  void manage(Json schedule, bool remove) => run(() async {
    await widget.api.call(
      remove
          ? Operation.deleteMetadataSchedule
          : Operation.updateMetadataSchedule,
      path: {'id': schedule['id'] as String},
      body: remove
          ? null
          : {'etag': schedule['etag'], 'paused': schedule['paused'] != true},
    );
    if (mounted) schedules = listing();
  });
  @override
  Widget build(BuildContext context) => panel([
    TextField(
      controller: query,
      onSubmitted: (_) => load(false),
      decoration: InputDecoration(
        labelText: context.words.adminFindBook,
        suffixIcon: IconButton(
          tooltip: context.words.adminSearch,
          onPressed: busy ? null : () => load(false),
          icon: const WpGlyph(Icons.search),
        ),
      ),
    ),
    if (busy) const LinearProgressIndicator(),
    if (error != null) Text(error!),
    if (titles.isNotEmpty)
      ConstrainedBox(
        constraints: const BoxConstraints(maxHeight: 310),
        child: ListView.builder(
          primary: false,
          shrinkWrap: true,
          itemCount: titles.length,
          itemBuilder: (c, i) {
            final book = titles[i];
            return CheckboxListTile(
              contentPadding: EdgeInsets.zero,
              title: Text(book.title),
              value: selected.containsKey(book.id),
              onChanged: busy
                  ? null
                  : (on) => setState(() {
                      if (on == true) {
                        selected[book.id] = book.title;
                      } else {
                        selected.remove(book.id);
                      }
                    }),
            );
          },
        ),
      ),
    if (next != null)
      TextButton(
        onPressed: busy ? null : () => load(true),
        child: Text(context.words.clientMoreBooks),
      ),
    actions([
      for (final m in {
        'now': 'Run now',
        if (widget.schedule) ...{'daily': 'Every night', 'weekly': 'Weekly'},
      }.entries)
        ChoiceChip(
          label: Text(m.value),
          selected: m.key == mode,
          onSelected: busy ? null : (_) => setState(() => mode = m.key),
        ),
    ]),
    if (mode != 'now')
      actions([
        for (final t in ['01:00', '03:00', '05:00'])
          ChoiceChip(
            label: Text(t),
            selected: t == time,
            onSelected: (_) => setState(() => time = t),
          ),
      ]),
    if (mode == 'weekly')
      actions([
        for (final d in weekdays.indexed)
          ChoiceChip(
            label: Text(d.$2),
            selected: d.$1 + 1 == day,
            onSelected: (_) => setState(() => day = d.$1 + 1),
          ),
      ]),
    gap(12),
    Text(context.words.clientChoosingBooksSendsTheirTextToYour),
    actions([
      FilledButton(
        onPressed: busy || selected.isEmpty ? null : prepare,
        child: Text(
          '${mode == 'now' ? 'Prepare' : 'Schedule'} (${selected.length})',
        ),
      ),
      if (selected.isNotEmpty)
        TextButton(
          onPressed: busy ? null : () => setState(selected.clear),
          child: Text(context.words.adminClear),
        ),
    ]),
    FutureBuilder<List<Json>>(
      future: schedules,
      builder: (c, s) => Column(
        children: [
          for (final row in s.data ?? <Json>[])
            ListTile(
              contentPadding: EdgeInsets.zero,
              title: Text(
                '${row['rule'] == 'weekly' ? weekdays[(row['dayOfWeek'] as int) - 1] : 'Every night'} · ${row['localTime']}',
              ),
              subtitle: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(
                    '${items(row, 'items').length} books · ${row['paused'] == true ? 'Paused' : row['nextRunLocal'] ?? '—'}',
                  ),
                  actions([
                    TextButton(
                      onPressed: busy ? null : () => manage(row, false),
                      child: Text(
                        row['paused'] == true
                            ? context.words.adminResume
                            : context.words.adminPause,
                      ),
                    ),
                    TextButton(
                      onPressed: busy ? null : () => manage(row, true),
                      child: Text(context.words.commonRemove),
                    ),
                  ]),
                ],
              ),
            ),
        ],
      ),
    ),
  ]);
}
