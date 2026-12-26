import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/admin_door.dart';
import '../../data/api.dart';
import '../../data/biometrics.dart';
import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../devices/approval_prompt.dart';
import '../devices/words.dart';
import '../i18n/language.dart';
import '../server/live_tile.dart';
import '../server/settings_list.dart';
import '../settings/heading.dart';
import '../settings/phone_rows.dart';
import 'decision.dart';

typedef AdminDevices = ({
  ({String title, String note, VoidCallback run})? offer,
  Future<void> Function() open,
});

class AdminDevicesScope extends StatefulWidget {
  const AdminDevicesScope(
    this.api, {
    required this.builder,
    this.newCode,
    super.key,
  });
  final Future<void> Function()? newCode;
  final Api api;
  final Widget Function(BuildContext context, AdminDevices? devices) builder;
  @override
  State<AdminDevicesScope> createState() => _AdminDevicesScope();
}

class _AdminDevicesScope extends State<AdminDevicesScope> {
  late final door = AdminDoor(widget.api);
  AdminAccess? access;
  BiometricKind kind = BiometricKind.none;
  bool ready = false, forgotten = false;

  @override
  void initState() {
    super.initState();
    unawaited(load());
  }

  Future<void> load() async {
    try {
      final found = await door.access();
      final biometric = await door.kind();
      final kept = switch (door.biometrics) {
        final KeptSecrets secrets => await secrets.kept(door.secretName),
        _ => true,
      };
      if (!mounted) return;
      setState(() {
        access = found;
        kind = biometric;
        forgotten =
            found != null &&
            found.trusted &&
            biometric != BiometricKind.none &&
            (!found.deviceSecret || !kept);
        ready = true;
      });
    } on Object catch (_) {
      if (mounted) setState(() => ready = true);
    }
  }

  bool get byCode => access?.password != true && widget.newCode != null;

  Future<void> link() async {
    final w = context.words;
    if (byCode) {
      await widget.newCode!();
      if (mounted) await load();
      return;
    }
    if (access?.password != true) {
      toast(context, w.adminLinkNeedsPassword);
      return;
    }
    var kept = false;
    final linked = await adminPassword(context, (password) async {
      try {
        kept = await door.link(password);
        return null;
      } on ApiFailure catch (e, trace) {
        return switch (e.code) {
          'admin_needs_password' => w.adminLinkNeedsPassword,
          'admin_linked_elsewhere' => w.adminLinkElsewhere,
          _ => Error.throwWithStackTrace(e, trace),
        };
      }
    });
    if (!mounted) return;
    if (linked) {
      toast(context, kept ? w.adminLinkDone : w.adminLinkPasswordOnly);
    }
    await load();
  }

  Future<void> _open() async {
    await openPreference<void>(context, TrustedDevicesPage(widget.api));
    if (mounted) await load();
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final plain = kind == BiometricKind.none && displayOf(context).roomy;
    final offered = plain
        ? access?.canLink == true && access?.password == true
        : access?.canLink == true || forgotten;
    return widget.builder(
      context,
      !ready
          ? null
          : (
              offer: offered
                  ? (
                      title: plain
                          ? w.wideAdminOffer
                          : w.adminLinkOffer(biometricName(w, kind)),
                      note: byCode ? w.newAdminNewCode : w.adminLinkNote,
                      run: link,
                    )
                  : null,
              open: _open,
            ),
    );
  }
}

class AdminLinkOffer extends StatelessWidget {
  const AdminLinkOffer(this.devices, {super.key});
  final AdminDevices? devices;

  @override
  Widget build(BuildContext context) => switch (devices?.offer) {
    null => const SizedBox.shrink(),
    final offer => SettingsGroup(footer: offer.note, [
      SettingsLine(
        offer.title,
        action: true,
        leading: const LiveTile(ServerPlace.permissions),
        open: offer.run,
      ),
    ]),
  };
}

class AdminDevicesAround extends StatelessWidget {
  const AdminDevicesAround(this.devices, this.child, {super.key});
  final AdminDevices? devices;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final offer = devices?.offer;
    final overview = KeyedSubtree(
      key: const ValueKey('overview'),
      child: child,
    );
    final rows = PhoneGroup(
      [
        if (offer != null)
          PhoneRow(
            offer.title,
            leading: const PreferenceIcon('identity', Icons.shield_outlined),
            tint: Tones.of(context).accent,
            disclosure: false,
            onTap: offer.run,
          ),
        PhoneRow(
          context.words.adminTrustedDevices,
          leading: const PreferenceIcon('devices', Icons.phone_iphone),
          onTap: devices?.open,
        ),
      ],
      indent: 62,
      footer: offer?.note,
    );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: devices == null
          ? [overview]
          : offer == null
          ? [overview, rows]
          : [rows, overview],
    );
  }
}

class TrustedDevicesPage extends StatefulWidget {
  const TrustedDevicesPage(this.api, {super.key});
  final Api api;
  @override
  State<TrustedDevicesPage> createState() => _TrustedDevicesPage();
}

class _TrustedDevicesPage extends State<TrustedDevicesPage> {
  late final door = AdminDoor(widget.api);
  late Future<TrustedAdminDevices> trusted = door.trusted();
  bool busy = false;

  void refresh() => setState(() {
    trusted = door.trusted();
  });

  Future<void> change(
    String title,
    String body,
    String confirm,
    Future<void> Function() work,
  ) async {
    if (busy) return;
    final agreed = await ownerDecision(
      context,
      title,
      body,
      confirm,
      destructive: true,
    );
    if (agreed != true || !mounted) return;
    setState(() => busy = true);
    try {
      await work();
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
    return PhoneSettingsPage(w.adminTrustedDevices, [
      Pending(trusted, (found) {
        final account = found.account;
        return Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            PhoneGroup(
              [
                if (found.devices.isEmpty)
                  PhoneRow(
                    w.adminTrustedNone,
                    tint: Tones.of(context).secondary,
                  ),
                for (final device in found.devices)
                  PhoneRow(
                    deviceTitle(w, device.name_, device.kind),
                    subtitle: device.current
                        ? w.devicesThisDevice
                        : deviceActivity(context, device.lastActiveAt),
                    leading: WpGlyph(deviceIcon(device.kind), size: 26),
                    disclosure: false,
                    trailing: WpGlyph(
                      Icons.close_rounded,
                      size: 20,
                      color: Tones.of(context).secondary,
                      semanticLabel: w.commonRemove,
                    ),
                    onTap: busy
                        ? null
                        : () => change(
                            w.adminTrustedRemove(
                              deviceTitle(w, device.name_, device.kind),
                            ),
                            w.adminTrustedRemoveNote,
                            w.commonRemove,
                            () => door.distrust(device),
                          ),
                  ),
              ],
              indent: 60,
              footer: account == null
                  ? w.adminTrustedNoneNote
                  : w.adminTrustedNote(account),
            ),
          ],
        );
      }, retry: refresh),
    ]);
  }
}
