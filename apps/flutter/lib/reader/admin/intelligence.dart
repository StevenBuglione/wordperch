import '../i18n/language.dart';
import 'package:flutter/material.dart';
import '../../data/picker.dart'
    if (dart.library.js_interop) '../../data/web_picker.dart';
import 'common.dart';
import 'disclosures.dart';
import 'metadata.dart';
import 'runtime.dart';

class OwnerIntelligence extends StatelessWidget {
  const OwnerIntelligence(this.api, this.reader, {super.key});
  final Api api;
  final bool reader;
  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      OwnerSection(api, Operation.adminSettings, (c, value, page) {
        final operator = value['codexOperator'] == true;
        void update(Json input) =>
            page.send(Operation.updateAdminSettings, body: input);
        Widget gate(
          String label,
          String key,
          bool available,
          List<String> terms,
        ) {
          final active = value[key] == true;
          return panel([
            SwitchListTile(
              contentPadding: EdgeInsets.zero,
              title: Text(label),
              subtitle: Text(
                !available && !active
                    ? key == 'codexVoice'
                          ? context.words.clientEnableTheOperatorPlanFirst
                          : context.words.clientUnavailableOnThisServer
                    : operator && key != 'claudeReaders'
                    ? 'Operator · ${value['codexOperatorName'] ?? "You"}'
                    : context.words.clientEachReaderSignsInSeparately,
              ),
              value: active,
              onChanged: !available && !active
                  ? null
                  : (on) async {
                      if (on &&
                          key == 'claudeReaders' &&
                          !await confirm(
                            c,
                            label,
                            terms.join('\n\n'),
                            claudeConfirm,
                          )) {
                        return;
                      }
                      update({key: on});
                    },
            ),
            for (final t in terms)
              Padding(
                padding: const EdgeInsets.only(top: 10),
                child: Text(t, style: const TextStyle(color: muted)),
              ),
          ]);
        }

        final open = value['readerOpenCode'] as Json?;
        final fixed = open?['fixed'] == true;
        return Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            if (open != null)
              panel([
                SwitchListTile(
                  contentPadding: EdgeInsets.zero,
                  title: Text(context.words.adminOpencodeSwitch),
                  subtitle: const Text(openNote),
                  value: open['on'] == true,
                  onChanged: fixed
                      ? null
                      : (on) => update({
                          'readerOpenCode': {'on': on},
                        }),
                ),
                const Text(freeTrade),
                gap(14),
                SelectableText('Free model · ${open['freeModel'] ?? "—"}'),
                if (fixed)
                  Text(context.words.adminOpencodeFixed)
                else
                  actions([
                    TextButton(
                      onPressed: () async {
                        final input = await ownerForm(
                          c,
                          context.words.settingsFreeModel,
                          [
                            OwnerField(
                              'freeModel',
                              context.words.clientOpenRouterModelID,
                              value: open['freeModel'] as String? ?? '',
                              hint: 'Use the exact name ending in :free.',
                            ),
                          ],
                        );
                        if (c.mounted && input != null) {
                          update({'readerOpenCode': input});
                        }
                      },
                      child: Text(context.words.clientChangeFreeModel),
                    ),
                    TextButton(
                      onPressed: openFreeModels,
                      child: Text(context.words.adminFindFreeModels),
                    ),
                  ]),
              ]),
            ContainerStatus(api),
            section(context.words.adminClaudeReaders),
            gate(
              'Allow readers to connect their own Claude plan',
              'claudeReaders',
              value['claudeOffered'] == true,
              claudeTerms,
            ),
            section(context.words.adminCodexOperator),
            gate(
              'Allow the operator’s ChatGPT plan through Codex',
              'codexOperator',
              value['codexOffered'] == true,
              codexTerms,
            ),
            gate(
              'Allow the operator’s ChatGPT voice through Codex',
              'codexVoice',
              operator,
              voiceTerms,
            ),
          ],
        );
      }),
      MetadataJobs(api),
      PrepareTitles(api, reader),
      _Access(api),
    ],
  );
}

class _Access extends StatefulWidget {
  const _Access(this.api);
  final Api api;
  @override
  State<_Access> createState() => _AccessState();
}

class _AccessState extends State<_Access> {
  String? model;
  bool busy = false;
  late Future<List<Json>> models = load();
  Future<List<Json>>? grants;
  Map<String, String> get query => {'model': ?model};
  Future<List<Json>> load() async {
    final all = (await widget.api.call(Operation.adminIntelligence)).objects;
    model = all.firstOrNull?['id'] as String?;
    grants = fetch();
    return all;
  }

  Future<List<Json>> fetch() async => (await widget.api.call(
    Operation.listProviderGrants,
    query: query,
  )).objects;
  Future<void> change(
    Json reader,
    bool allowed, {
    bool schedule = false,
  }) async {
    if (busy) return;
    setState(() => busy = true);
    try {
      await widget.api.call(
        Operation.changeProviderGrant,
        path: {'id': reader['id'] as String},
        query: query,
        body: {'allowed': allowed, 'canSchedule': schedule},
      );
    } catch (e) {
      if (mounted) toast(context, humanError(e));
    }
    if (mounted) {
      setState(() {
        grants = fetch();
        busy = false;
      });
    }
  }

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      section(context.words.adminLocalModelAccess),
      Pending(
        models,
        (data) => Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            actions([
              for (final m in data)
                ChoiceChip(
                  label: Text(
                    '${m['label']}${m['status'] == 'offline' ? ' · Offline' : ''}',
                  ),
                  selected: model == m['id'],
                  onSelected: busy
                      ? null
                      : (_) => setState(() {
                          model = m['id'] as String;
                          grants = fetch();
                        }),
                ),
            ]),
            Pending(
              grants!,
              (rows) => Column(
                children: [
                  if (rows.isEmpty) Text(context.words.clientNoReadersYet),
                  for (final row in rows)
                    panel([
                      SwitchListTile(
                        contentPadding: EdgeInsets.zero,
                        title: Text(row['name'] as String),
                        value: row['allowed'] == true,
                        onChanged: busy ? null : (v) => change(row, v),
                      ),
                      if (row['allowed'] == true)
                        SwitchListTile(
                          contentPadding: EdgeInsets.zero,
                          title: Text('Scheduling for ${row['name']}'),
                          value: row['canSchedule'] == true,
                          onChanged: busy
                              ? null
                              : (v) => change(row, true, schedule: v),
                        ),
                    ]),
                ],
              ),
              retry: () => setState(() => grants = fetch()),
            ),
          ],
        ),
        retry: () => setState(() => models = load()),
      ),
    ],
  );
}
