import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/devices.dart';
import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../devices/words.dart';
import '../i18n/language.dart';
import '../settings/heading.dart';
import '../settings/phone_rows.dart';
import 'decision.dart';

class HouseholdDevicesPage extends StatefulWidget {
  const HouseholdDevicesPage(this.api, this.reader, this.name, {super.key});
  final Api api;
  final String reader, name;
  @override
  State<HouseholdDevicesPage> createState() => _HouseholdDevicesPage();
}

class _HouseholdDevicesPage extends State<HouseholdDevicesPage> {
  late final service = Devices(widget.api);
  late Future<List<HouseholdDevice>> devices = service.of(widget.reader);
  bool busy = false;

  void refresh() => setState(() {
    devices = service.of(widget.reader);
  });

  Future<void> signOut(HouseholdDevice device) async {
    if (busy) return;
    final agreed = await ownerDecision(
      context,
      (w) => w.devicesSignOutNamed(deviceTitle(w, device.name_, device.kind)),
      (w) =>
          '${w.readerTold(widget.name)}\n\n${w.devicesSignOutTheirs(widget.name)}',
      (w) => w.settingsSignOut,
      destructive: true,
    );
    if (agreed != true || !mounted) return;
    setState(() => busy = true);
    try {
      await service.signOutOf(widget.reader, device.id);
    } on Object catch (e) {
      if (mounted) toast(context, humanError(e));
    }
    if (!mounted) return;
    busy = false;
    refresh();
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    return PhoneSettingsPage(w.devicesOf(widget.name), [
      Pending(
        devices,
        (all) => PhoneGroup(
          [
            if (all.isEmpty)
              PhoneRow(w.devicesNone, tint: Tones.of(context).secondary),
            for (final device in all)
              PhoneRow(
                deviceTitle(w, device.name_, device.kind),
                subtitle: deviceActivity(context, device.lastActiveAt),
                leading: WpGlyph(deviceIcon(device.kind), size: 26),
                disclosure: false,
                trailing: Text(
                  w.settingsSignOut,
                  style: type(
                    PhoneType.heading,
                    color: Tones.of(context).accent,
                  ),
                ),
                onTap: busy ? null : () => signOut(device),
              ),
          ],
          indent: 60,
          footer: w.devicesHouseholdNote,
        ),
        retry: refresh,
      ),
    ]);
  }
}
