import 'package:flutter/material.dart';
import 'common.dart';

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
      final settings = Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          section('Server'),
          panel([
            ListTile(
              contentPadding: EdgeInsets.zero,
              title: Text(name),
              subtitle: const Text('Server name'),
              trailing: const Icon(Icons.edit_outlined),
              onTap: () async {
                final input = await ownerForm(c, 'Server name', [
                  OwnerField('name', 'Name', value: name),
                ]);
                if (input != null && input['name'] != name) update(input);
              },
            ),
            SelectableText(api.server.toString()),
            Text('Version ${overview["version"]}'),
            Text('Kavita · ${overview["kavitaOrigin"] ?? "Not connected"}'),
          ]),
          section('Signing in'),
          SwitchListTile(
            contentPadding: EdgeInsets.zero,
            title: const Text('Show covers behind sign-in'),
            subtitle: Text(
              'Display covers on sign-in and TV pairing. ${overview["signInCovers"] ?? 0} so far.',
            ),
            value: value['signInCovers'] != false,
            onChanged: (v) => update({'signInCovers': v}),
          ),
          section(
            'Offline copies',
            '${used.toStringAsFixed(2)} of $size GB used. The server keeps open books and the next in a series available during library outages. It removes the least recently read first and keeps books in progress.',
          ),
          actions([
            for (final n in [1, 2, 5, 10, 20, 50, 100])
              ChoiceChip(
                label: Text('$n GB'),
                selected: n == size,
                onSelected: (on) {
                  if (on) update({'offlineCacheGb': n});
                },
              ),
          ]),
          section('Lending'),
          SwitchListTile(
            contentPadding: EdgeInsets.zero,
            title: const Text('Readers can lend books'),
            subtitle: const Text(
              'Loans last 21 days and can be renewed once. Borrowers read on this server without downloading. Turning this off ends all loans immediately. Borrowers keep their notes and places.',
            ),
            value: value['lending'] != false,
            onChanged: (v) => update({'lending': v}),
          ),
        ],
      );
      final recover = Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          section(
            'Owner access',
            'If you lose this browser’s owner session, run this on the server host and enter the code on the setup page.',
          ),
          panel([
            const SelectableText(
              'docker compose exec wordperch wordperch admin recover',
              style: TextStyle(fontFamily: 'monospace'),
            ),
          ]),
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
