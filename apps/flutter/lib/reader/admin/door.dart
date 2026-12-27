import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/access.dart';
import '../../data/admin_door.dart';
import '../../data/api.dart' show ApiFailure;
import '../../data/biometrics.dart';
import '../../kit.dart';
import '../../ui/haptics.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../devices/approval_prompt.dart';
import '../devices/words.dart';
import '../i18n/language.dart';
import '../lock/scope.dart';
import '../phone_sign_in.dart';
import '../settings/item.dart';
import '../settings/phone_rows.dart';
import 'admins_only.dart';
import 'new_account.dart';
import 'new_admin.dart';
import 'owner_sign_in.dart';

class AdminEntrance extends StatefulWidget {
  const AdminEntrance(
    this.access, {
    required this.entered,
    this.byCode = false,
    this.runsServer = false,
    super.key,
  });
  final Access access;
  final bool byCode, runsServer;
  final VoidCallback entered;
  @override
  State<AdminEntrance> createState() => _AdminEntrance();
}

class _AdminEntrance extends State<AdminEntrance> {
  late final door = AdminDoor(widget.access.api);
  late final _lock = AppLockScope.of(context);
  AdminAccess? access;
  BiometricKind kind = BiometricKind.none;
  Timer? next;
  Retold? problemSaid;
  String? get problem => problemSaid?.call(shownWords);
  bool loading = true, busy = false;
  late bool code = widget.byCode;
  String? waiting, reader;

  @override
  void initState() {
    super.initState();
    unawaited(load());
  }

  @override
  void dispose() {
    next?.cancel();
    super.dispose();
  }

  Future<void> load() async {
    final lock = _lock;
    AdminAccess? found;
    var biometric = BiometricKind.none;
    try {
      found = await door.access();
      biometric = await door.kind();
    } on Object catch (_) {}
    if (!mounted) return;
    setState(() {
      access = found;
      kind = biometric;
      loading = false;
      waiting = switch (found?.approval) {
        final asked? when asked.state != AdminApprovalStatus.refused =>
          asked.id,
        _ => null,
      };
    });
    if (waiting != null) {
      follow();
    } else if (!code && found != null && found.trusted && found.deviceSecret) {
      await lock?.whenOpen();
      await open();
    }
  }

  Future<void> run(Future<Retold?> Function() work) async {
    if (busy || !mounted) return;
    setState(() {
      busy = true;
      problemSaid = null;
    });
    Retold? failure;
    try {
      failure = await work();
    } on Object catch (e) {
      failure = (_) => humanError(e);
    }
    if (!mounted) return;
    setState(() {
      busy = false;
      problemSaid = failure;
    });
  }

  Future<void> open() => run(() async {
    final w = context.words;
    final held = access!;
    final result = await door.openHere(held, w.adminDoorReason);
    if (result == DoorResult.opened) {
      enter();
      return null;
    }
    if (result == DoorResult.needsPassword && held.password) {
      return _withPassword();
    }
    return doorSaid(result);
  });

  Future<void> usePassword() => run(_withPassword);

  Future<Retold?> _withPassword() async {
    if (!mounted) return null;
    final opened = await adminPassword(
      context,
      (password) async => doorSaid(await door.openWithPassword(password)),
    );
    if (opened) enter();
    return null;
  }

  void enter() {
    if (!mounted) return;
    Haptics.success();
    widget.entered();
  }

  Future<void> redeemed() async {
    String? name;
    AdminAccess? latest;
    var accounts = false;
    if (displayOf(context).mobile) {
      try {
        latest = await door.access();
        if (latest?.afterCode == true) {
          name = (await widget.access.restore())?.name;
          accounts = !latest!.password;
        }
      } on Object catch (_) {}
    }
    if (!mounted) return;
    if (name == null) {
      widget.entered();
      return;
    }
    if (accounts) {
      final result = await openNewAccount(
        context,
        door,
        name,
        reason: NewAccountReason.code,
      );
      if (!mounted) return;
      if (result == NewAccountResult.newCode) {
        setState(() => code = true);
      } else {
        widget.entered();
      }
      return;
    }
    setState(() {
      access = latest;
      reader = name;
    });
  }

  Future<void> ask() => run(() async {
    final asked = await door.ask();
    if (!mounted) return null;
    waiting = asked.id;
    follow();
    return null;
  });

  void follow() {
    next?.cancel();
    next = Timer(const Duration(seconds: 3), () => unawaited(poll()));
  }

  Future<void> poll() async {
    final id = waiting;
    if (id == null || !mounted) return;
    AdminAccess? latest;
    try {
      latest = await door.access();
    } on Object catch (_) {
      follow();
      return;
    }
    if (!mounted) return;
    final approval = latest?.approval;
    if (approval?.id == id && approval!.state == AdminApprovalStatus.waiting) {
      follow();
      return;
    }
    if (approval?.id != id || approval!.state == AdminApprovalStatus.refused) {
      setState(() {
        waiting = null;
        access = latest;
        problemSaid = (w) => approval == null || approval.id != id
            ? w.adminApprovalOver
            : w.adminApprovalRefused;
      });
      return;
    }
    await run(() async {
      try {
        await door.finish(id);
      } on ApiFailure catch (e) {
        waiting = null;
        return e.code == 'admin_needs_password'
            ? (ReaderStrings w) => w.adminLinkNeedsPassword
            : (ReaderStrings w) => w.adminApprovalOver;
      }
      waiting = null;
      access = await door.access();
      return null;
    });
    await _lock?.whenOpen();
    if (mounted && access?.trusted == true) await open();
  }

  @override
  Widget build(BuildContext context) {
    if (loading) {
      return const Padding(
        padding: EdgeInsets.symmetric(vertical: 80),
        child: Center(child: CircularProgressIndicator.adaptive()),
      );
    }
    final held = access;
    if (reader case final name?) {
      return NewAdmin(
        door,
        name,
        kind: kind,
        password: held?.password ?? false,
        done: widget.entered,
        newCode: () => setState(() {
          reader = null;
          code = true;
        }),
      );
    }
    if (!code && !widget.runsServer && held?.adminsOnly == true) {
      return const AdminsOnly();
    }
    if (code ||
        held == null ||
        !held.linked ||
        !held.trusted && !held.canAsk && waiting == null) {
      return OwnerSignIn(widget.access, entered: () => unawaited(redeemed()));
    }
    final w = context.words;
    final tones = Tones.of(context);
    final asking = !held.trusted;
    final secret = held.deviceSecret && kind != BiometricKind.none;
    return Align(
      alignment: Alignment.topCenter,
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 520),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            gap(28),
            WpGlyph(
              asking ? Icons.phone_iphone : Icons.shield_outlined,
              size: 56,
              color: tones.accent,
            ),
            gap(18),
            Semantics(
              header: true,
              liveRegion: waiting != null,
              child: text(
                waiting != null
                    ? w.adminDoorWaiting
                    : asking
                    ? (displayOf(context).roomy
                          ? w.wideAdminDoorAskTitle
                          : w.adminDoorAskTitle)
                    : w.adminDoorTitle,
                26,
                bold: true,
                align: TextAlign.center,
                phone: PhoneText.heading,
              ),
            ),
            gap(8),
            Padding(
              padding: const EdgeInsets.symmetric(horizontal: 16),
              child: text(
                waiting != null
                    ? w.adminDoorWaitingNote
                    : asking
                    ? w.adminDoorAskNote
                    : w.adminDoorNote,
                PhoneType.row,
                height: 1.35,
                color: muted,
                align: TextAlign.center,
              ),
            ),
            gap(28),
            if (problem case final message?)
              Semantics(
                liveRegion: true,
                child: Padding(
                  padding: const EdgeInsets.fromLTRB(16, 0, 16, 16),
                  child: text(
                    message,
                    PhoneType.heading,
                    height: 1.3,
                    color: tones.notice,
                    align: TextAlign.center,
                  ),
                ),
              ),
            if (waiting != null)
              const Center(child: CircularProgressIndicator.adaptive())
            else if (asking)
              PhoneSignInButton(busy: busy, submit: ask, label: w.adminDoorAsk)
            else
              PhoneSignInButton(
                busy: busy,
                submit: secret ? open : usePassword,
                label: w.adminDoorOpenWith(
                  biometricName(w, secret ? kind : BiometricKind.none),
                ),
              ),
            gap(28),
            PhoneGroup([
              if (!asking && secret && held.password)
                SettingsItem(
                  w.adminDoorUsePassword,
                  action: SettingAction.perform,
                  onTap: busy ? null : usePassword,
                ),
              SettingsItem(
                w.adminDoorUseCode,
                action: SettingAction.perform,
                onTap: busy
                    ? null
                    : () => setState(() {
                        next?.cancel();
                        code = true;
                      }),
              ),
            ]),
          ],
        ),
      ),
    );
  }
}
