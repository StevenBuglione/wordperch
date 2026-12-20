import 'package:flutter/material.dart';

import '../data/alerts/alerts.dart';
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
        final form = host.form;
        final status = switch (alerts.status) {
          'on' =>
            'While WordPerch is closed, news comes through ${host.service}.',
          'background' =>
            'While WordPerch is closed, this $form checks for news when the system lets it, about every 15 minutes or longer.',
          'unavailable' =>
            'Alerts reach this $form only while WordPerch is open.',
          'failed' =>
            "Couldn't reach your server to set up alerts while WordPerch is closed. They work while it's open.",
          'none' =>
            'No kind of news is set to alert on this $form. Choose ${form == "phone" ? "All devices or Phone alerts" : "All devices"} above.',
          _ => 'Alerts are off on this $form. News still waits in your Inbox.',
        };
        final ValueChanged<bool>? change = working
            ? null
            : (value) => _attempt(
                () async => await alerts.enable(value)
                    ? null
                    : "Alerts are off for WordPerch in this $form's settings. Turn them on there first.",
              );
        return AccountGroup(context.words.settingsOnThisDevice, [
          if (displayOf(context).mobile)
            PhoneToggle(
              'Alerts on this $form',
              alerts.enabled,
              change,
              subtitle: status,
            )
          else
            SwitchListTile.adaptive(
              title: Text('Alerts on this $form'),
              subtitle: Text(status),
              value: alerts.enabled,
              onChanged: change,
            ),
          if (alerts.status == 'on')
            Semantics(
              container: true,
              child: SettingsItem(
                context.words.settingsTestAlert,
                detail:
                    'Checks that news reaches this $form while WordPerch is closed.',
                action: SettingAction.perform,
                disclose: true,
                onTap: working
                    ? null
                    : () => _attempt(
                        () async => await alerts.test()
                            ? 'Sent. It should arrive in a moment, even if you close WordPerch.'
                            : "Your server couldn't send it. Alerts still work while WordPerch is open.",
                      ),
              ),
            ),
        ]);
      },
    );
  }
}
