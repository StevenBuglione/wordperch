import 'package:material_ui/material_ui.dart';

import '../data/alerts/alerts.dart';
import '../data/alerts/device.dart';
import '../kit.dart';
import 'account_controls.dart';
import 'components.dart';
import 'i18n/language.dart';
import 'settings/item.dart';
import 'settings/phone_rows.dart';

class AlertControls extends StatefulWidget {
  const AlertControls(this.alerts, {super.key});
  final DeviceAlerts alerts;
  @override
  State<AlertControls> createState() => _Controls();
}

class _Controls extends State<AlertControls> {
  bool working = false;
  Future<void> _attempt(Future<String?> Function() action) async {
    if (working) return;
    setState(() => working = true);
    try {
      final message = await action();
      if (message != null && mounted) toast(context, message);
    } finally {
      if (mounted) setState(() => working = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final alerts = widget.alerts;
    return ListenableBuilder(
      listenable: alerts,
      builder: (c, _) {
        final host = alerts.device;
        if (host == null) {
          if (displayOf(c).mobile) {
            return Padding(
              padding: const EdgeInsetsDirectional.fromSTEB(20, 0, 18, 12),
              child: text(
                context.words.settingsNoAlertsNote,
                17.5,
                color: muted,
                phone: PhoneText.body,
              ),
            );
          }
          return text(
            displayOf(c).couch
                ? context.words.clientThisTVDoesnTAlertNewsWaits
                : context.words.settingsNoAlertsNote,
            15,
            color: muted,
          );
        }
        final w = c.words;
        final form = host.form;
        final phone = form == 'phone';
        final (device, here) = displayOf(c).roomy || form == 'computer'
            ? (w.wideDevice, w.wideSettingsThisPhone)
            : phone
            ? (w.settingsDevicePhone, w.settingsThisPhone)
            : (w.settingsDeviceTablet, w.settingsThisTablet);
        final status = switch (alerts.status) {
          'on' => w.appAlertsClosedOn(switch (host.route) {
            AlertRoute.push => w.settingsAlertsThroughPush,
            AlertRoute.relay => w.settingsAlertsThroughRelay,
            AlertRoute.browser => w.settingsAlertsThroughBrowser,
          }),
          'background' => w.appAlertsClosedBackground(device),
          'unavailable' => w.appAlertsClosedUnavailable(device),
          'failed' => w.appAlertsClosedFailed,
          'none' => w.appAlertsClosedNonePhone(device),
          _ => w.appAlertsClosedOff(device),
        };
        final ValueChanged<bool>? change = working
            ? null
            : (value) => _attempt(
                () async => await alerts.enable(value)
                    ? null
                    : w.settingsAlertsBlocked(here),
              );
        return AccountGroup(context.words.settingsOnThisDevice, [
          if (displayOf(context).mobile)
            PhoneToggle(
              w.settingsAlertsToggle(here),
              alerts.enabled,
              change,
              subtitle: status,
            )
          else
            SwitchListTile.adaptive(
              title: Text(w.settingsAlertsToggle(here)),
              subtitle: Text(status),
              value: alerts.enabled,
              onChanged: change,
            ),
          if (alerts.status == 'on')
            Semantics(
              container: true,
              child: SettingsItem(
                context.words.settingsTestAlert,
                detail: w.settingsTestAlertNote(here),
                action: SettingAction.perform,
                disclose: true,
                onTap: working
                    ? null
                    : () => _attempt(
                        () async => await alerts.test()
                            ? w.settingsTestAlertSent
                            : w.settingsTestAlertFailed,
                      ),
              ),
            ),
        ]);
      },
    );
  }
}
