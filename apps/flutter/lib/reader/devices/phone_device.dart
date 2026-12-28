import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/devices.dart';
import '../../ui/leave_page.dart';
import '../../ui/wp_glyph.dart';
import '../admin/decision.dart';
import '../admin/owner_form.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../reader_exit.dart';
import '../remote_screen.dart';
import '../session_host.dart';
import '../settings/heading.dart';
import '../settings/item.dart';
import '../settings/phone_rows.dart';
import 'tv_question.dart';
import 'words.dart';

class PhoneDevice extends StatefulWidget {
  const PhoneDevice(this.session, this.device, {super.key});
  final LibrarySession session;
  final SignedInDevice device;
  @override
  State<PhoneDevice> createState() => _PhoneDevice();
}

class _PhoneDevice extends State<PhoneDevice> {
  late final service = Devices(widget.session.api);
  SignedInDevice get device => widget.device;
  late String? name = device.name_;
  bool busy = false;

  Future<void> run(Future<void> Function() work) async {
    if (busy) return;
    setState(() => busy = true);
    try {
      await work();
    } on Object catch (e) {
      if (mounted) {
        toast(
          context,
          e is ApiFailure && e.code == 'device_notifications_off'
              ? context.words.devicesNotificationsOff
              : e is ApiFailure && e.code == 'device_not_found'
              ? context.words.devicesGone
              : humanError(e),
        );
      }
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  Future<void> rename() async {
    final w = context.words;
    final form = await ownerForm(context, (w) => w.devicesRename, [
      OwnerField('name', (w) => w.adminName, value: name ?? ''),
    ]);
    final next = form?['name']?.trim();
    if (next == null || next == name || !mounted) return;
    if (next.length > 60) {
      toast(context, w.devicesNameTooLong);
      return;
    }
    await run(() async {
      await service.rename(device.id, next);
      if (mounted) setState(() => name = next);
    });
  }

  Future<void> test() => run(() async {
    final sent = await service.test(device.id);
    if (mounted) {
      toast(
        context,
        sent ? context.words.devicesTestSent : context.words.devicesTestFailed,
      );
    }
  });

  Future<void> signOut() async {
    if (device.current) {
      await signOutReader(
        context,
        widget.session,
        () => SessionHost.finish(context),
      );
      return;
    }
    final tv = device.kind == SignedInDeviceKind.tv;
    final agreed = await ownerDecision(
      context,
      (w) => w.devicesSignOutNamed(deviceTitle(w, name, device.kind)),
      (w) => tv ? w.clientThisTVWillNeedANewCode : w.devicesSignOutNote,
      (w) => w.settingsSignOut,
      destructive: true,
    );
    if (agreed != true || !mounted) return;
    await run(() async {
      await holdPage(context, () => service.signOut(device.id));
      if (mounted) leavePage(context);
    });
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final tv = device.kind == SignedInDeviceKind.tv;
    final title = deviceTitle(w, name, device.kind);
    return PhoneSettingsPage(title, [
      PhoneGroup([
        PhoneRow(w.adminName, value: title, onTap: busy ? null : rename),
        PhoneRow(w.devicesType, value: deviceKind(w, device.kind)),
        PhoneRow(
          w.devicesLastActive,
          value: device.current
              ? w.devicesActiveNow
              : deviceActivity(context, device.lastActiveAt),
        ),
        if (device.reading case final book?)
          PhoneRow(w.devicesReadingNow, value: book),
      ]),
      if (tv)
        PhoneGroup(
          [
            PhoneRow(
              w.settingsRemote,
              leading: const WpGlyph(Icons.tv, size: 26),
              onTap: busy
                  ? null
                  : () => showRemote(context, widget.session, device.id, title),
            ),
            AskFirstRow(widget.session, device.id),
          ],
          footer: displayOf(context).roomy
              ? w.wideTvAskFirstNote
              : w.tvAskFirstNote,
        )
      else
        PhoneGroup([
          SettingsItem(
            w.devicesTest,
            action: SettingAction.perform,
            onTap: busy ? null : test,
          ),
        ]),
      if (tv && widget.session.reader.canAsk)
        TvAiGroup(widget.session, device.id),
      PhoneGroup([
        SettingsItem(
          tv ? w.settingsDisconnect : w.settingsSignOut,
          action: SettingAction.destructive,
          onTap: busy ? null : signOut,
        ),
      ], footer: tv || device.current ? null : w.devicesSignOutNote),
    ]);
  }
}
