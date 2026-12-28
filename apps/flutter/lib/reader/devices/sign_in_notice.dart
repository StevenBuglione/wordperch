import 'package:material_ui/material_ui.dart';

import '../../data/admin_door.dart';
import '../../data/devices.dart';
import '../../domain/news.dart';
import '../admin/common.dart' show dateAt;
import '../admin/decision.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../lock/scope.dart';
import '../settings/heading.dart';
import '../slots.dart';
import 'approval_prompt.dart';

Future<void> answerSecurityNotice(
  BuildContext context,
  LibrarySession session,
  News news,
) async {
  final w = context.words;
  final lock = AppLockScope.of(context);
  try {
    final door = AdminDoor(session.api);
    final asking = await door.requests();
    await lock?.whenOpen();
    if (!context.mounted) return;
    if (asking != null && asking.isNotEmpty) {
      await askIsThisYou(context, door, asking.first, me: session.reader.name);
      return;
    }
    final device = news.device;
    if (device == null) {
      final look = await ownerDecision(
        context,
        (_) => news.title,
        (_) => '${news.body}\n\n${dateAt(context, news.at)}',
        (w) => w.devicesSeeYours,
        dismiss: (w) => w.commonClose,
        destructive: false,
      );
      if (look == true && context.mounted) {
        await openPreference<void>(context, devicesPage(session));
      }
      return;
    }
    final remove = await ownerDecision(
      context,
      (_) => news.title,
      (_) => news.body,
      (w) => w.devicesNotMe,
      dismiss: (w) => w.devicesItWasMe,
      destructive: true,
    );
    if (remove != true) return;
    await Devices(session.api).signOut(device);
    if (context.mounted) toast(context, w.devicesSignedOut);
  } on Object catch (e) {
    if (context.mounted) toast(context, humanError(e));
  }
}
