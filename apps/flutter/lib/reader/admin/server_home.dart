import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../i18n/language.dart';
import '../settings/fresh.dart';
import '../settings/phone_rows.dart';
import 'backups.dart';
import 'common.dart';
import 'music.dart';
import 'place.dart';
import 'server_address.dart';
import 'server_status.dart';
import 'server_update.dart';

class ServerHome extends StatefulWidget {
  const ServerHome(
    this.api,
    this.overview, {
    required this.open,
    required this.setUp,
    super.key,
  });
  final Api api;
  final Json overview;
  final ValueChanged<OwnerPlace> open;
  final VoidCallback setUp;

  @override
  State<ServerHome> createState() => _ServerHomeState();
}

class _ServerHomeState extends State<ServerHome> with KeepsFresh<ServerHome> {
  Api get api => widget.api;
  ValueChanged<OwnerPlace> get open => widget.open;
  late bool music = OwnerMusic.known(api) ?? false;
  late bool address = SecureAddress.known(api) ?? false;

  @override
  void initState() {
    super.initState();
    unawaited(look());
  }

  @override
  Future<void> look() async {
    final (songs, secure) = await (
      OwnerMusic.offered(api),
      SecureAddress.offered(api),
    ).wait;
    if (!mounted || (songs, secure) == (music, address)) return;
    setState(() {
      music = songs;
      address = secure;
    });
  }

  bool _shows(OwnerPlace place) => switch (place) {
    OwnerPlace.advanced => false,
    OwnerPlace.music => music,
    OwnerPlace.address => address,
    _ => true,
  };

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      ServerStatus(api, widget.overview, open: open, setUp: widget.setUp),
      PhoneGroup([
        for (final place in OwnerPlace.server)
          if (place == OwnerPlace.backups)
            PlaceRow(place, (_) => BackupsPage.open(context, api))
          else if (_shows(place))
            PlaceRow(place, open),
        ServerUpdateRow(
          api,
          leading: const PreferenceIcon('updates', Icons.refresh),
        ),
        ServerNameRow(api),
      ], indent: 62),
      PhoneGroup([PlaceRow(OwnerPlace.advanced, open)], indent: 62),
    ],
  );
}

class PlaceRow extends StatelessWidget {
  const PlaceRow(this.place, this.open, {super.key});
  final OwnerPlace place;
  final ValueChanged<OwnerPlace> open;
  @override
  Widget build(BuildContext context) => PhoneRow(
    place.title(context.words, phone: true),
    leading: PreferenceIcon(place.name, place.icon),
    onTap: () => open(place),
  );
}

class ServerNameRow extends StatefulWidget {
  const ServerNameRow(this.api, {super.key});
  final Api api;
  @override
  State<ServerNameRow> createState() => _ServerNameRowState();
}

class _ServerNameRowState extends State<ServerNameRow>
    with KeepsFresh<ServerNameRow> {
  String? name;

  @override
  void initState() {
    super.initState();
    unawaited(_load());
  }

  @override
  Future<void> look() => _load();

  Future<void> _load() async {
    try {
      final settings = await widget.api.get(Operation.adminSettings);
      if (mounted) setState(() => name = settings['name'] as String? ?? '');
    } on Object catch (_) {}
  }

  Future<void> _rename() async {
    final w = context.words;
    final input = await ownerForm(context, w.clientServerName, [
      OwnerField('name', w.adminName, value: name ?? ''),
    ]);
    if (input == null || input['name'] == name || !mounted) return;
    try {
      final saved = await widget.api.get(
        Operation.updateAdminSettings,
        body: {'name': input['name']},
      );
      if (mounted) {
        setState(() => name = saved['name'] as String? ?? input['name']);
      }
    } on Object catch (error) {
      if (mounted) toast(context, humanError(error));
    }
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    return PhoneRow(
      w.clientServerName,
      leading: const PreferenceIcon('server', Icons.dns_outlined),
      value: name == '' ? w.serverNameMissing : name,
      onTap: name == null ? null : _rename,
    );
  }
}
