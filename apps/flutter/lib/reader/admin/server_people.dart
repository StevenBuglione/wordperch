import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../i18n/language.dart';
import '../perch/look.dart';
import '../server/home_card.dart';
import '../server/ledge.dart';
import '../server/list_action.dart';
import '../server/live_tile.dart';
import '../server/moment.dart';
import '../server/person_bird.dart';
import '../server/settings_list.dart';
import '../settings/fresh.dart';
import '../settings/heading.dart';
import 'common.dart';
import 'person_page.dart';
import 'place.dart';
import 'readers.dart';
import 'trusted_devices.dart';

class ServerPeople extends StatelessWidget {
  const ServerPeople(this.api, this.devices, {required this.open, super.key});
  final Api api;
  final AdminDevices? devices;
  final ValueChanged<OwnerPlace> open;

  @override
  Widget build(BuildContext context) =>
      OwnerSection(api, Operation.adminReaders, (context, data, page) {
        final w = context.words;
        final all = items(data, 'readers');
        final here = all.where((r) => r['active'] == true).length;
        final unnamed = withoutUsername(all);
        return Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            LedgeCard(
              HomeMoment.clock,
              art: PeopleOnLine(perchPalette(context).dark, here, 0),
              picture: here == 0
                  ? w.clientNoReadersYet
                  : w.serverPeoplePicture(here),
              words: CardWords(
                here == 0
                    ? w.clientNoReadersYet
                    : w.serverPeopleCount(
                        here,
                        MaterialLocalizations.of(context).formatDecimal(here),
                      ),
                note: here < 2 ? w.serverInviteNote : null,
              ),
            ),
            AdminLinkOffer(devices),
            SettingsGroup([
              UnreadMessages(api, () => open(OwnerPlace.feedback)),
              if (devices case final devices?)
                SettingsLine(
                  w.adminTrustedDevices,
                  leading: const LiveTile(ServerPlace.devices),
                  open: devices.open,
                ),
            ]),
            SettingsGroup([
              ListAction(
                w.readerInviteTitle,
                Icons.person_add_alt,
                () => inviteAccount(context, page),
              ),
            ]),
            if (all.isNotEmpty)
              SettingsGroup(
                title: w.adminReaders,
                footer: unnamed == 0 ? null : w.readersUnnamed(unnamed),
                indent: ListMeasure.start + 36 + ListMeasure.beside,
                [
                  for (final (i, reader) in all.indexed)
                    _person(context, page, reader, i),
                ],
              ),
          ],
        );
      });

  Widget _person(
    BuildContext context,
    OwnerSectionState page,
    Json reader,
    int index,
  ) {
    final w = context.words;
    final away = reader['active'] == false;
    return SettingsLine(
      reader['name'] as String,
      value: [
        if (reader['role'] == 'admin') w.personRoleAdmin,
        if (away)
          w.adminReaderRemoved
        else if (reader['signedIn'] != true)
          w.adminReaderSignedOut,
      ].join(' · '),
      leading: Padding(
        padding: const EdgeInsets.symmetric(vertical: 8),
        child: PersonBird(index, away: away),
      ),
      open: () async {
        await openPreference<void>(
          context,
          PersonPage(api, reader['id'] as String, reader['name'] as String),
        );
        if (page.mounted) await page.reload();
      },
    );
  }
}

class UnreadMessages extends StatefulWidget {
  const UnreadMessages(this.api, this.open, {super.key});
  final Api api;
  final VoidCallback open;

  @override
  State<UnreadMessages> createState() => _UnreadMessagesState();
}

class _UnreadMessagesState extends State<UnreadMessages>
    with KeepsFresh<UnreadMessages> {
  int _unread = 0;

  @override
  void initState() {
    super.initState();
    unawaited(look());
  }

  @override
  Future<void> look() async {
    try {
      final data = await widget.api.get(Operation.adminFeedback);
      final unread = items(
        data,
        'items',
      ).where((item) => item['state'] == 'new').length;
      if (mounted) setState(() => _unread = unread);
    } on Object catch (_) {}
  }

  @override
  Widget build(BuildContext context) => SettingsLine(
    OwnerPlace.feedback.title(context.words, phone: true),
    leading: const LiveTile(ServerPlace.messages),
    badge: _unread,
    open: widget.open,
  );
}
