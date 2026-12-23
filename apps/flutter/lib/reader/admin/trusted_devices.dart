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
import '../settings/heading.dart';
import '../settings/item.dart';
import '../settings/phone_rows.dart';
import 'decision.dart';

class AdminDevicesCard extends StatefulWidget {
  const AdminDevicesCard(
    this.api, {
    required this.child,
    this.list = true,
    this.newCode,
    super.key,
  });
  final bool list;
  final Future<void> Function()? newCode;
  final Api api;
  final Widget child;
  @override
  State<AdminDevicesCard> createState() => _AdminDevicesCard();
}

class _AdminDevicesCard extends State<AdminDevicesCard> {
  late final door = AdminDoor(widget.api);
  AdminAccess? access;
  BiometricKind kind = BiometricKind.none;
  bool ready = false, forgotten = false, busy = false;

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
    if (busy) return;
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
    final password = await adminPassword(context);
    if (password == null || !mounted) return;
    setState(() => busy = true);
    try {
      final kept = await door.link(password);
      if (mounted) {
        toast(context, kept ? w.adminLinkDone : w.adminLinkPasswordOnly);
      }
    } on Object catch (e) {
      if (mounted) {
        toast(context, switch (e) {
          ApiFailure(code: 'admin_proof_rejected') => w.adminDoorWrongPassword,
          ApiFailure(code: 'admin_needs_password') => w.adminLinkNeedsPassword,
          ApiFailure(code: 'admin_linked_elsewhere') => w.adminLinkElsewhere,
          _ => humanError(e),
        });
      }
    }
    if (!mounted) return;
    setState(() => busy = false);
    await load();
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final offer = access?.canLink == true || forgotten;
    final overview = KeyedSubtree(
      key: const ValueKey('overview'),
      child: widget.child,
    );
    if (!ready || !offer && !widget.list) {
      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [overview],
      );
    }
    final devices = PhoneGroup(
      [
        if (offer)
          PhoneRow(
            w.adminLinkOffer(biometricName(w, kind)),
            leading: const PreferenceIcon('identity', Icons.shield_outlined),
            tint: Tones.of(context).accent,
            disclosure: false,
            onTap: busy ? null : link,
          ),
        if (widget.list)
          PhoneRow(
            w.adminTrustedDevices,
            leading: const PreferenceIcon('devices', Icons.phone_iphone),
            onTap: () async {
              await openPreference<void>(
                context,
                TrustedDevicesPage(widget.api),
              );
              if (mounted) await load();
            },
          ),
      ],
      indent: 62,
      footer: !offer
          ? null
          : byCode
          ? w.newAdminNewCode
          : w.adminLinkNote,
    );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: offer ? [devices, overview] : [overview, devices],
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
            if (account != null)
              PhoneGroup([
                SettingsItem(
                  w.adminUnlinkAccount,
                  action: SettingAction.destructive,
                  onTap: busy
                      ? null
                      : () => change(
                          w.adminUnlinkAsk(account),
                          w.adminUnlinkNote,
                          w.adminUnlinkAccount,
                          door.unlink,
                        ),
                ),
              ], footer: w.adminUnlinkNote),
          ],
        );
      }, retry: refresh),
    ]);
  }
}
