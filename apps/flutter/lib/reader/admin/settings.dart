import 'package:material_ui/material_ui.dart';

import '../../ui/readable_text.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import '../settings/phone_choice.dart';
import '../settings/phone_rows.dart';
import 'code_commands.dart';
import 'common.dart';
import 'update_steps.dart';

class OwnerSettings extends StatelessWidget {
  const OwnerSettings(this.api, {super.key});
  final Api api;
  @override
  Widget build(BuildContext context) => OwnerSection(
    api,
    Operation.adminOverview,
    (c, overview, _) => OwnerSection(api, Operation.adminSettings, (
      c,
      value,
      page,
    ) {
      void update(Json change) =>
          page.send(Operation.updateAdminSettings, body: change);
      final size = value['offlineCacheGb'] as int? ?? 5;
      final used = (value['offlineCacheUsed'] as int? ?? 0) / 1000000000;
      final name = value['name'] as String? ?? '';
      Future<void> rename() async {
        final input = await ownerForm(c, context.words.clientServerName, [
          OwnerField('name', context.words.adminName, value: name),
        ]);
        if (input != null && input['name'] != name) update(input);
      }

      const limits = [1, 2, 5, 10, 20, 50, 100];
      final w = context.words;
      final count = overview['signInCovers'] as int? ?? 0;
      final covers = count > 0
          ? w.adminCoversNoteCount(count)
          : w.adminCoversNote;
      final recovery = CodeCommands(
        api,
        builder: (_, commands) => CodeCommandText(commands),
      );
      if (displayOf(c).readerChrome) {
        return Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            PhoneGroup([
              PhoneRow(w.clientServerName, value: name, onTap: rename),
              PhoneRow(
                w.adminVersion,
                value: overview['version']?.toString() ?? '—',
              ),
              PhoneRow(
                'Kavita',
                value: overview['kavitaOrigin'] as String? ?? '—',
              ),
              Padding(
                padding: const EdgeInsets.all(18),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    text(w.settingsServerAddress, 17, color: muted),
                    gap(4),
                    ReadableText(api.server.toString()),
                  ],
                ),
              ),
            ], title: w.adminServer),
            UpdateSteps(api),
            PhoneGroup([
              PhoneToggle(
                w.adminCoversToggle,
                value['signInCovers'] == true,
                (v) => update({'signInCovers': v}),
              ),
            ], footer: covers),
            PhoneGroup([
              PhoneChoice(
                w.adminOfflineCopies,
                {for (final n in limits) n: w.adminOfflineLimit(n)},
                size,
                (n) => update({'offlineCacheGb': n}),
                fallback: w.adminOfflineLimit(size),
              ),
            ], footer: w.adminOfflineNote(used.toStringAsFixed(2), size)),
            PhoneGroup([
              PhoneToggle(
                w.adminLendingToggle,
                value['lending'] != false,
                (v) => update({'lending': v}),
              ),
            ], footer: w.clientLoansLast21DaysAndCanBe),
            PhoneGroup(
              [Padding(padding: const EdgeInsets.all(18), child: recovery)],
              title: w.adminOwnerAccess,
              footer: w.adminOwnerAccessNote,
            ),
          ],
        );
      }
      final settings = Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          section(context.words.adminServer),
          panel([
            ListTile(
              contentPadding: EdgeInsets.zero,
              title: Text(name),
              subtitle: Text(context.words.clientServerName),
              trailing: const WpGlyph(Icons.edit_outlined),
              onTap: rename,
            ),
            ReadableText(api.server.toString()),
            Text('Version ${overview["version"]}'),
            Text('Kavita · ${overview["kavitaOrigin"] ?? "Not connected"}'),
          ]),
          UpdateSteps(api),
          section(context.words.adminSigningIn),
          OwnerToggle(
            title: context.words.adminCoversToggle,
            subtitle: covers,
            value: value['signInCovers'] == true,
            onChanged: (v) => update({'signInCovers': v}),
          ),
          section(
            context.words.adminOfflineCopies,
            '${used.toStringAsFixed(2)} of $size GB used. The server keeps open books and the next in a series available during library outages. It removes the least recently read first and keeps books in progress.',
          ),
          actions([
            for (final n in limits)
              ChoiceChip(
                label: Text('$n GB'),
                selected: n == size,
                onSelected: (on) {
                  if (on) update({'offlineCacheGb': n});
                },
              ),
          ]),
          section(context.words.adminLending),
          OwnerToggle(
            title: context.words.adminLendingToggle,
            subtitle: context.words.clientLoansLast21DaysAndCanBe,
            value: value['lending'] != false,
            onChanged: (v) => update({'lending': v}),
          ),
        ],
      );
      final recover = Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          section(
            context.words.adminOwnerAccess,
            context.words.adminOwnerAccessNote,
          ),
          panel([recovery]),
        ],
      );
      return LayoutBuilder(
        builder: (_, b) => b.maxWidth > 760
            ? Row(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Expanded(child: settings),
                  gap(30),
                  SizedBox(width: 306, child: recover),
                ],
              )
            : Column(children: [settings, recover]),
      );
    }),
  );
}
