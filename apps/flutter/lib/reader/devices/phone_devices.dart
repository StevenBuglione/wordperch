import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/devices.dart';
import '../../domain/device_groups.dart';
import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../admin/decision.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../settings/fresh.dart';
import '../settings/heading.dart';
import '../settings/item.dart';
import '../settings/pane.dart';
import '../settings/phone_disclosure.dart';
import '../settings/phone_rows.dart';
import '../wide/settings_devices.dart';
import '../wide/settings_sheet.dart';
import 'approval_prompt.dart';
import 'connect_phone.dart';
import 'connect_tv.dart';
import 'phone_device.dart';
import 'words.dart';

class PhoneDevices extends StatefulWidget {
  const PhoneDevices(this.session, {this.initialCode, super.key});
  final LibrarySession session;
  final String? initialCode;
  @override
  State<PhoneDevices> createState() => _PhoneDevices();
}

class _PhoneDevices extends State<PhoneDevices> {
  late final service = Devices(widget.session.api);
  late Future<SignedInDevices> devices = service.mine();
  Set<(String, bool)> _tvs = const {};
  Timer? _arriving;
  bool busy = false;

  @override
  void initState() {
    super.initState();
    _tvs = _known;
    widget.session.tvs.addListener(_tvsMoved);
    if (widget.initialCode case final code?) {
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted) unawaited(connect(code));
      });
    }
  }

  @override
  void dispose() {
    _arriving?.cancel();
    widget.session.tvs.removeListener(_tvsMoved);
    super.dispose();
  }

  void _awaitTv([int looks = 5]) {
    _arriving?.cancel();
    if (looks == 0) return;
    _arriving = Timer(const Duration(seconds: 2), () {
      widget.session.tvs.look();
      unawaited(_look());
      _awaitTv(looks - 1);
    });
  }

  void _tvsMoved() {
    final before = _tvs;
    _tvs = _known;
    if (!setEquals(before, _tvs)) unawaited(_look());
  }

  Set<(String, bool)> get _known => {
    for (final tv in widget.session.tvs.all) (tv.id, tv.live),
  };

  Future<void> _look() async {
    try {
      final now = await service.mine();
      if (!mounted || busy) return;
      setState(() {
        devices = SynchronousFuture(now);
      });
    } on ApiFailure catch (_) {}
  }

  void refresh() {
    if (!mounted) return;
    setState(() {
      devices = service.mine();
    });
  }

  Future<void> connect([String? code]) async {
    final connected = await openSettingsForm<bool>(
      context,
      ConnectTvPage(widget.session.api, code: code),
      height: 300,
    );
    if (connected != true || !mounted) return;
    refresh();
    _awaitTv();
  }

  void connectPhone() => unawaited(
    openSettingsForm<void>(
      context,
      ConnectPhonePage(widget.session.api),
      height: 560,
    ),
  );

  Future<void> open(SignedInDevice device) async {
    await openPreference<void>(context, PhoneDevice(widget.session, device));
    refresh();
  }

  Future<void> signOutOthers({required bool withPassword}) async {
    if (busy) return;
    final w = context.words;
    if (withPassword) {
      final done = await adminPassword(
        context,
        (password) async {
          await service.signOutOthers(password: password);
          return null;
        },
        title: (w) => w.devicesSignOutOthersAsk,
        detail: (w) => w.devicesSignOutOthersNote,
        ok: (w) => w.devicesSignOutOthersDo,
      );
      if (!done || !mounted) return;
      toastUnseen(context, w.devicesSignedOutOthers);
      refresh();
      return;
    } else {
      final agreed = await ownerDecision(
        context,
        (w) => w.devicesSignOutOthersAsk,
        (w) => w.devicesSignOutOthersNote,
        (w) => w.devicesSignOutOthersDo,
        destructive: true,
      );
      if (agreed != true) return;
    }
    if (!mounted) return;
    setState(() => busy = true);
    try {
      await service.signOutOthers();
      if (mounted) toastUnseen(context, w.devicesSignedOutOthers);
    } on Object catch (e) {
      if (mounted) toast(context, humanError(e));
    }
    if (!mounted) return;
    busy = false;
    refresh();
  }

  Future<void> signOutUnused(List<SignedInDevice> unused) async {
    if (busy) return;
    final agreed = await ownerDecision(
      context,
      (w) => w.devicesUnusedSignOutAsk,
      (w) => w.devicesUnusedSignOutNote,
      (w) => w.devicesSignOutOthersDo,
      destructive: true,
    );
    if (agreed != true || !mounted) return;
    setState(() => busy = true);
    try {
      for (final device in unused) {
        await service.signOut(device.id);
      }
    } on Object catch (e) {
      if (mounted) toast(context, humanError(e));
    }
    if (!mounted) return;
    busy = false;
    refresh();
  }

  Widget row(SignedInDevice device) {
    final w = context.words;
    final activity = deviceActivity(context, device.lastActiveAt);
    return PhoneRow(
      deviceTitle(w, device.name_, device.kind),
      subtitle: switch (device.reading) {
        final book? => w.devicesReading(book),
        null => activity,
      },
      leading: WpGlyph(deviceIcon(device.kind), size: 26),
      onTap: busy ? null : () => open(device),
    );
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final tones = Tones.of(context);
    Widget adding(String title, VoidCallback open) => PhoneRow(
      title,
      leading: WpGlyph(Icons.add, size: 26, color: tones.accent),
      tint: tones.accent,
      disclosure: false,
      onTap: busy ? null : open,
    );
    Widget group(String title, List<SignedInDevice> items) => items.isEmpty
        ? const SizedBox.shrink()
        : PhoneGroup([for (final d in items) row(d)], title: title, indent: 60);
    final page = PhoneSettingsPage(w.settingsSectionDevices, [
      Pending(
        devices,
        (all) {
          final found = DeviceGroups(all.devices, DateTime.now());
          if (SettingsPane.holds(context)) {
            return WideDevices(found, (
              open: (device) => unawaited(open(device)),
              connectPhone: connectPhone,
              connectTv: () => unawaited(connect()),
              leaveUnused: (unused) => unawaited(signOutUnused(unused)),
              leaveOthers: () => unawaited(
                signOutOthers(withPassword: all.passwordToSignOutOthers),
              ),
            ), busy: busy);
          }
          return Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              if (found.here case final here?)
                group(w.devicesThisDevice, [here]),
              PhoneGroup(
                [
                  for (final device in found.handhelds) row(device),
                  adding(w.devicesConnectPhone, connectPhone),
                ],
                title: w.devicesHandhelds,
                indent: 60,
              ),
              PhoneGroup(
                [
                  for (final tv in found.tvs) row(tv),
                  adding(w.clientConnectTV, connect),
                ],
                title: w.devicesTvs,
                indent: 60,
              ),
              group(w.devicesBrowsers, found.browsers),
              group(w.devicesOther, found.unknown),
              if (found.unused.isNotEmpty)
                PhoneDisclosure(
                  w.devicesUnused,
                  key: const ValueKey('devices.unused'),
                  value: '${found.unused.length}',
                  indent: 60,
                  footer: w.devicesUnusedNote,
                  [
                    for (final device in found.unused) row(device),
                    if (found.unused.length > 1)
                      SettingsItem(
                        w.devicesUnusedSignOut,
                        action: SettingAction.destructive,
                        onTap: busy ? null : () => signOutUnused(found.unused),
                      ),
                  ],
                ),
              if (!found.alone)
                PhoneGroup([
                  SettingsItem(
                    w.devicesSignOutOthers,
                    action: SettingAction.destructive,
                    onTap: busy
                        ? null
                        : () => signOutOthers(
                            withPassword: all.passwordToSignOutOthers,
                          ),
                  ),
                ], footer: w.devicesSignOutOthersNote),
            ],
          );
        },
        retry: refresh,
        failure: (e) => Notice(
          e is ApiFailure && e.status == 404
              ? w.devicesNeedsUpdate
              : humanError(e),
          retry: refresh,
        ),
      ),
    ]);
    return FreshScope(refresh: _look, child: page);
  }
}
