import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api/calls.g.dart';
import '../../domain/server_glance.dart';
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
import '../settings/pane.dart';
import 'common.dart';
import 'person_page.dart';
import 'place.dart';
import 'readers.dart';
import 'server_watch.dart';
import 'trusted_devices.dart';

class ServerPeople extends StatelessWidget {
  const ServerPeople(this.api, this.devices, {required this.open, super.key});
  final Api api;
  final AdminDevices? devices;
  final ValueChanged<OwnerPlace> open;

  @override
  Widget build(BuildContext context) => OwnerSection(
    api,
    Operation.adminReaders,
    (context, data, page) {
      final w = context.words;
      final all = items(data, 'readers');
      final here = all.where((r) => r['active'] == true).length;
      final unnamed = withoutUsername(all);
      final invited = (data['invited'] as List? ?? const []).cast<String>();
      final card = LedgeCard(
        HomeMoment.clock,
        art: PeopleOnLine(perchPalette(context).dark, here, invited.length),
        picture: here == 0 ? w.clientNoReadersYet : w.serverPeoplePicture(here),
        words: CardWords(
          here == 0
              ? w.clientNoReadersYet
              : w.serverPeopleCount(
                  here,
                  MaterialLocalizations.of(context).formatDecimal(here),
                ),
          note:
              _invited(context, invited) ??
              (here < 2 ? w.serverInviteNote : null),
        ),
      );
      final offer = AdminLinkOffer(devices);
      final lines = _PeopleLines(api, devices, open);
      final invite = SettingsGroup([
        ListAction(
          w.readerInviteTitle,
          Icons.person_add_alt,
          () => inviteAccount(context, page),
        ),
      ]);
      final readers = [
        if (all.isNotEmpty)
          SettingsGroup(
            title: SettingsPane.holds(context) ? null : w.adminReaders,
            footer: unnamed == 0 ? null : w.readersUnnamed(unnamed),
            indent: ListMeasure.start + 36 + ListMeasure.beside,
            [
              for (final (i, reader) in all.indexed)
                _person(context, page, reader, i),
            ],
          ),
      ];
      return PaneFlow(
        [card, offer, lines, invite, ...readers],
        head: [card],
        first: [...readers, invite],
        second: [lines, offer],
      );
    },
  );

  static String? _invited(BuildContext context, List<String> names) {
    final w = context.words;
    if (names.isEmpty) return null;
    if (names.singleOrNull case final name? when name.trim().isNotEmpty) {
      return w.serverInvitedNamed(name);
    }
    return w.serverInvitationsOpen(names.length, '${names.length}');
  }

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

class _PeopleLines extends StatefulWidget {
  const _PeopleLines(this.api, this.devices, this.open);
  final Api api;
  final AdminDevices? devices;
  final ValueChanged<OwnerPlace> open;

  @override
  State<_PeopleLines> createState() => _PeopleLinesState();
}

class _PeopleLinesState extends State<_PeopleLines>
    with KeepsFresh<_PeopleLines> {
  int _unread = 0;
  int? _devices;
  bool? _helpers;

  @override
  void initState() {
    super.initState();
    unawaited(look());
  }

  @override
  Future<void> look() => Future.wait([_glance(), _lookAtHelpers()]);

  Future<void> _lookAtHelpers() async {
    try {
      final found = await ApiCalls(widget.api).adminHelpers();
      if (mounted) setState(() => _helpers = found.on);
    } on Object catch (_) {}
  }

  Future<void> _glance() async {
    try {
      final glance = ServerGlance.from(
        await widget.api.get(Operation.serverGlance),
      );
      _show(glance.messages, glance.devices);
    } on Object catch (_) {
      try {
        _show(await unreadMessages(widget.api), null);
      } on Object catch (_) {}
    }
  }

  void _show(int unread, int? devices) {
    if (!mounted) return;
    setState(() {
      _unread = unread;
      _devices = devices;
    });
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    return SettingsGroup([
      SettingsLine(
        OwnerPlace.feedback.title(w, phone: true),
        leading: const LiveTile(ServerPlace.messages),
        badge: _unread,
        open: () => widget.open(OwnerPlace.feedback),
      ),
      if (widget.devices case final devices?)
        SettingsLine(
          w.adminTrustedDevices,
          value: switch (_devices) {
            final count? when count > 0 => '$count',
            _ => null,
          },
          leading: const LiveTile(ServerPlace.devices),
          open: () async {
            await devices.open();
            await look();
          },
        ),
      if (_helpers case final on?)
        SettingsLine(
          w.helpersTitle,
          value: on ? null : w.commonOff,
          leading: const LiveTile(ServerPlace.helpers),
          open: () => widget.open(OwnerPlace.helpers),
        ),
    ]);
  }
}
