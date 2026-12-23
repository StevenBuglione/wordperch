import 'package:material_ui/material_ui.dart';

import '../../data/admin_door.dart';
import '../../data/devices.dart';
import '../../domain/news.dart';
import '../admin/decision.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../lock/scope.dart';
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
      await askIsThisYou(context, door, asking.first);
      return;
    }
    final device = news.device;
    if (device == null) {
      toast(context, w.devicesGone);
      return;
    }
    final remove = await ownerDecision(
      context,
      news.title,
      news.body,
      w.devicesNotMe,
      dismiss: w.devicesItWasMe,
      destructive: true,
    );
    if (remove != true) return;
    await Devices(session.api).signOut(device);
    if (context.mounted) toast(context, w.devicesSignedOut);
  } on Object catch (e) {
    if (context.mounted) toast(context, humanError(e));
  }
}
