import 'package:material_ui/material_ui.dart';

import '../i18n/language.dart';
import '../settings/item.dart';
import '../settings/phone_rows.dart';
import 'collector.dart';
import 'common.dart';
import 'place.dart';
import 'server_home.dart';

class OwnerAdvanced extends StatelessWidget {
  const OwnerAdvanced(this.api, this.open, {super.key});
  final Api api;
  final ValueChanged<OwnerPlace> open;

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      PhoneGroup([
        for (final place in OwnerPlace.inAdvanced)
          if (api.powers.develop || place != OwnerPlace.customPlugins)
            PlaceRow(place, open),
      ], indent: 62),
      _UsualHome(api),
      RecordsCollector(api),
    ],
  );
}

class _UsualHome extends StatefulWidget {
  const _UsualHome(this.api);
  final Api api;
  @override
  State<_UsualHome> createState() => _UsualHomeState();
}

class _UsualHomeState extends State<_UsualHome> {
  late Future<Json> home = widget.api.get(Operation.adminHome);
  bool busy = false;

  Future<void> restore() async {
    setState(() => busy = true);
    try {
      await widget.api.call(
        Operation.updateAdminHome,
        body: {'frozen': false, 'pin': ''},
      );
      home = widget.api.get(Operation.adminHome);
    } on Object catch (error) {
      if (mounted) toast(context, humanError(error));
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  @override
  Widget build(BuildContext context) => FutureBuilder(
    future: home,
    builder: (context, found) {
      final value = found.data;
      final held =
          value != null &&
          (value['frozen'] != null || (value['pinned'] ?? '') != '');
      if (!held) return const SizedBox.shrink();
      final w = context.words;
      return PhoneGroup([
        SettingsItem(
          w.serverUsualHome,
          action: SettingAction.perform,
          onTap: busy ? null : restore,
        ),
      ], footer: w.serverUsualHomeNote);
    },
  );
}
