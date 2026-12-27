import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/admin_door.dart';
import '../../data/api.dart' show ApiFailure;
import '../../data/biometrics.dart';
import '../../kit.dart';
import '../../ui/haptics.dart';
import '../components.dart';
import '../devices/words.dart';
import '../i18n/language.dart';
import '../phone_sign_in.dart';
import '../primary_bar.dart';
import '../settings/item.dart';
import '../settings/phone_rows.dart';

class NewAdmin extends StatefulWidget {
  const NewAdmin(
    this.door,
    this.name, {
    required this.kind,
    required this.password,
    required this.done,
    required this.newCode,
    super.key,
  });
  final AdminDoor door;
  final String name;
  final BiometricKind kind;
  final bool password;
  final VoidCallback done, newCode;

  @override
  State<NewAdmin> createState() => _NewAdminState();
}

class _NewAdminState extends State<NewAdmin> {
  late bool possible = widget.kind != BiometricKind.none || widget.password;
  bool busy = false, late = false;
  Retold? problemSaid;
  String? get problem => problemSaid?.call(shownWords);

  @override
  void initState() {
    super.initState();
    _fromTheTop();
  }

  void _fromTheTop() => WidgetsBinding.instance.addPostFrameCallback((_) {
    if (mounted) Scrollable.maybeOf(context)?.position.jumpTo(0);
  });

  Future<void> confirm() async {
    if (busy) return;
    setState(() {
      busy = true;
      problemSaid = null;
    });
    final w = context.words;
    NewAdminResult? result;
    Retold? failure;
    try {
      result = await widget.door.linkAfterCode(password: widget.password);
    } on ApiFailure catch (e) {
      late = const {'admin_code_needed', 'owner_required'}.contains(e.code);
      final ended = late;
      failure = (w) => ended
          ? w.newAdminLate
          : e.code == 'admin_linked_elsewhere'
          ? w.adminLinkElsewhere
          : humanError(e);
    } on Object catch (e) {
      failure = (_) => humanError(e);
    }
    if (!mounted) return;
    if (result == null || result == NewAdminResult.needsBiometrics) {
      setState(() {
        busy = false;
        problemSaid = failure;
        if (result != null) possible = false;
      });
      if (!possible) _fromTheTop();
      return;
    }
    Haptics.success();
    toast(
      context,
      result == NewAdminResult.ready
          ? w.newAdminDone(widget.name)
          : w.adminLinkPasswordOnly,
    );
    widget.done();
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final tones = Tones.of(context);
    return Align(
      alignment: Alignment.topCenter,
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 520),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            gap(28),
            ExcludeSemantics(
              child: Center(child: AccountPortrait(widget.name, 72)),
            ),
            gap(18),
            Semantics(
              header: true,
              liveRegion: true,
              child: Padding(
                padding: const EdgeInsets.symmetric(horizontal: 16),
                child: text(
                  possible ? w.newAdminTitle(widget.name) : w.newAdminOpenTitle,
                  26,
                  bold: true,
                  align: TextAlign.center,
                  phone: PhoneText.heading,
                ),
              ),
            ),
            gap(8),
            Padding(
              padding: const EdgeInsets.symmetric(horizontal: 16),
              child: text(
                possible
                    ? displayOf(context).roomy
                          ? w.wideNewAdminNote(biometricName(w, widget.kind))
                          : w.newAdminNote(biometricName(w, widget.kind))
                    : w.newAdminOpenNote,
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
            PhoneSignInButton(
              busy: busy,
              submit: !possible
                  ? widget.done
                  : late
                  ? widget.newCode
                  : () => unawaited(confirm()),
              label: !possible
                  ? w.adminDoorContinue
                  : late
                  ? w.adminDoorUseCode
                  : w.newAdminConfirm(widget.name),
            ),
            if (possible) ...[
              gap(28),
              PhoneGroup([
                SettingsItem(
                  w.adminNotNow,
                  action: SettingAction.perform,
                  onTap: busy ? null : widget.done,
                ),
              ]),
            ],
          ],
        ),
      ),
    );
  }
}
