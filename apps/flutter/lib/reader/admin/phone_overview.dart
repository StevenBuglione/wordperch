import 'package:material_ui/material_ui.dart';

import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import '../settings/phone_rows.dart';
import 'common.dart';
import 'health.dart';
import 'place.dart';

class PhoneOwnerOverview extends StatelessWidget {
  const PhoneOwnerOverview(this.value, this.open, {super.key});
  final Json value;
  final ValueChanged<OwnerPlace> open;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final health = value['health'] as Json? ?? {};
    final origin = value['kavitaOrigin'] as String?;
    final waiting = value['pluginsWaiting'] as int? ?? 0;
    final alerts = <Widget>[
      if (origin == null)
        PhoneRow(
          w.clientConnectYourFirstLibrary,
          onTap: () => open(OwnerPlace.libraries),
        ),
      if ((health['diskPercent'] as int? ?? 0) >= 90)
        PhoneRow(w.clientStorageIsNearlyFullCheckTheDisk),
      if (waiting > 0)
        PhoneRow(
          w.adminAttentionPluginsWaiting(waiting, waiting),
          onTap: () => open(OwnerPlace.plugins),
        ),
      if (origin != null && value['readers'] == 0)
        PhoneRow(
          w.clientInviteYourFirstReader,
          onTap: () => open(OwnerPlace.readers),
        ),
    ];
    Widget group(List<OwnerPlace> places) => PhoneGroup([
      for (final place in places)
        PhoneRow(
          place == OwnerPlace.settings ? w.adminServerSettings : place.title(w),
          leading: PreferenceIcon(place.name, place.icon),
          onTap: () => open(place),
        ),
    ], indent: 62);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (alerts.isNotEmpty)
          PhoneGroup(alerts, title: w.adminJobsAttention)
        else
          PhoneGroup([
            PhoneRow(
              w.clientEverythingIsRunningNormally,
              subtitle: origin,
              leading: WpGlyph(
                Icons.check_circle,
                size: 30,
                color: Tones.of(context).isDark
                    ? const Color(0xff30d158)
                    : const Color(0xff248a3d),
              ),
              onTap: () => open(OwnerPlace.libraries),
            ),
          ]),
        group(const [
          OwnerPlace.libraries,
          OwnerPlace.readers,
          OwnerPlace.identity,
        ]),
        group(const [
          OwnerPlace.home,
          OwnerPlace.intelligence,
          OwnerPlace.plugins,
        ]),
        group(const [
          OwnerPlace.jobs,
          OwnerPlace.keys,
          OwnerPlace.feedback,
          OwnerPlace.settings,
        ]),
        ServerHealthGroup(
          value,
          kavita: alerts.isEmpty ? null : () => open(OwnerPlace.libraries),
        ),
      ],
    );
  }
}
