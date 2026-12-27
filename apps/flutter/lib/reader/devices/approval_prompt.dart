import 'package:flutter/scheduler.dart';
import 'package:material_ui/material_ui.dart';

import '../../data/admin_door.dart';
import '../../data/api.dart' show ApiFailure;
import '../../kit.dart';
import '../../ui/haptics.dart';
import '../../ui/wp_glyph.dart';
import '../admin/owner_form.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../phone_sign_in.dart';
import '../settings/form_sheet.dart';
import '../settings/item.dart';
import '../settings/phone_rows.dart';
import 'words.dart';

typedef PasswordCheck = Future<Retold?> Function(String password);

Future<bool> adminPassword(
  BuildContext context,
  PasswordCheck check, {
  Worded? title,
  Worded? detail,
  Worded? ok,
}) async {
  var accepted = false;
  Future<Retold?>? checking;
  Future<Retold?> send(Map<String, String> values) async {
    try {
      final problem = await check(values['password']!);
      accepted = problem == null;
      return problem;
    } on Object catch (e) {
      return (ReaderStrings w) => switch (e) {
        ApiFailure(code: 'admin_proof_rejected') => w.adminDoorWrongPassword,
        ApiFailure(code: 'admin_locked' || 'request_rate_limited') =>
          w.adminDoorLocked,
        _ => humanError(e),
      };
    }
  }

  await ownerForm(
    context,
    (w) => title?.call(w) ?? w.adminDoorPasswordTitle,
    [
      OwnerField(
        'password',
        (w) => w.settingsPassword,
        secret: true,
        exact: true,
      ),
    ],
    detail: detail,
    ok: (w) => ok?.call(w) ?? w.adminDoorContinue,
    send: (values) => checking = send(values),
  );
  await checking;
  return accepted;
}

Future<void> askIsThisYou(
  BuildContext context,
  AdminDoor door,
  AdminApprovalRequest asking, {
  required String me,
}) => showPhoneForm(context, IsThisYou(door, asking, me: me));

class IsThisYou extends StatefulWidget {
  const IsThisYou(this.door, this.asking, {required this.me, super.key});
  final AdminDoor door;
  final AdminApprovalRequest asking;
  final String me;
  @override
  State<IsThisYou> createState() => _IsThisYou();
}

class _IsThisYou extends State<IsThisYou> {
  bool busy = false;
  Retold? problemSaid;
  String? get problem => problemSaid?.call(shownWords);

  Future<void> run(Future<Retold?> Function() work) async {
    if (busy) return;
    setState(() {
      busy = true;
      problemSaid = null;
    });
    Retold? failure;
    try {
      failure = await work();
    } on Object catch (e) {
      failure = (w) =>
          e is ApiFailure && _answered(e) ? w.adminApprovalOver : humanError(e);
    }
    if (!mounted) return;
    setState(() {
      busy = false;
      problemSaid = failure;
    });
  }

  void close(String message) {
    Haptics.success();
    final outside = Navigator.of(context).context;
    Navigator.pop(context);
    SchedulerBinding.instance.addPostFrameCallback((_) {
      if (outside.mounted) toast(outside, message);
    });
  }

  Future<void> approve() => run(() async {
    final w = context.words;
    final id = widget.asking.id;
    final result = await widget.door.approveHere(id, w.adminApprovalReason);
    if (result == DoorResult.needsPassword) {
      if (!mounted) return null;
      Retold? over;
      final accepted = await adminPassword(context, (password) async {
        try {
          return doorSaid(await widget.door.approveWithPassword(id, password));
        } on ApiFailure catch (e) {
          if (!_answered(e)) rethrow;
          over = (w) => w.adminApprovalOver;
          return null;
        }
      });
      if (accepted && over == null && mounted) close(w.adminApprovalDone);
      return over;
    }
    if (result == DoorResult.opened) {
      if (mounted) close(w.adminApprovalDone);
      return null;
    }
    return doorSaid(result);
  });

  Future<void> refuse() => run(() async {
    final w = context.words;
    await widget.door.signOutAsker(widget.asking.id);
    if (mounted) close(w.devicesSignedOut);
    return null;
  });

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final tones = Tones.of(context);
    final asking = widget.asking;
    final other = asking.account == widget.me ? null : asking.account;
    final at = TimeOfDay.fromDateTime(
      DateTime.fromMillisecondsSinceEpoch(asking.requestedAt * 1000),
    );
    return PopScope(
      canPop: !busy,
      child: SingleChildScrollView(
        padding: const EdgeInsets.fromLTRB(16, 26, 16, 8),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            WpGlyph(deviceIcon(asking.kind), size: 46, color: tones.accent),
            gap(14),
            Semantics(
              header: true,
              child: text(
                other == null
                    ? w.adminApprovalTitle
                    : w.addingAskOneAuthor(other),
                26,
                bold: true,
                align: TextAlign.center,
                phone: PhoneText.heading,
              ),
            ),
            gap(8),
            Padding(
              padding: const EdgeInsets.symmetric(horizontal: 12),
              child: text(
                other == null
                    ? w.adminApprovalBody
                    : w.adminApprovalOtherBody(other),
                PhoneType.row,
                height: 1.3,
                color: muted,
                align: TextAlign.center,
              ),
            ),
            gap(22),
            PhoneGroup([
              PhoneRow(
                w.devicesDevice,
                value: deviceTitle(w, asking.device, asking.kind),
              ),
              PhoneRow(w.adminApprovalAccount, value: asking.account),
              PhoneRow(
                w.adminApprovalTime,
                value: MaterialLocalizations.of(context).formatTimeOfDay(at),
              ),
            ], elevated: true),
            if (problem case final message?)
              Semantics(
                liveRegion: true,
                child: Padding(
                  padding: const EdgeInsets.fromLTRB(12, 0, 12, 16),
                  child: text(message, 15, color: tones.notice),
                ),
              ),
            PhoneSignInButton(
              busy: busy,
              submit: approve,
              label: other == null
                  ? w.adminApprovalYes
                  : w.adminApprovalOtherYes(other),
            ),
            gap(12),
            PhoneGroup([
              SettingsItem(
                other == null ? w.adminApprovalNo : w.adminApprovalOtherNo,
                action: SettingAction.destructive,
                onTap: busy ? null : refuse,
              ),
            ], elevated: true),
          ],
        ),
      ),
    );
  }
}

bool _answered(ApiFailure failure) => {404, 409}.contains(failure.status);

Retold? doorSaid(DoorResult result) => doorProblem(shownWords, result) == null
    ? null
    : (w) => doorProblem(w, result);

String? doorProblem(ReaderStrings w, DoorResult result) => switch (result) {
  DoorResult.opened => null,
  DoorResult.needsPassword => w.adminDoorNeedsPassword,
  DoorResult.wrongPassword => w.adminDoorWrongPassword,
  DoorResult.locked => w.adminDoorLocked,
  DoorResult.notTrusted => w.adminDoorNotTrusted,
};
