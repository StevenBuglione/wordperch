import 'package:flutter/widgets.dart';

import '../../data/adding/shared.dart';
import '../../data/admin_door.dart';
import '../../data/api.dart';
import '../admin/common.dart' show confirm;
import '../components.dart' show toast;
import '../devices/approval_prompt.dart';
import '../i18n/language.dart';
import 'words.dart';

Future<bool> removeShared(
  BuildContext context,
  SharedBooks shared,
  String book,
) async {
  final words = context.words;
  var gone = false;
  await attempt(context, () async {
    final (:opened, value: found) = await administering(
      context,
      shared.door,
      words.addingRemoveReason,
      () => shared.find(book),
    );
    if (!opened || !context.mounted) return;
    if (found == null) return toast(context, words.addingMovedOn);
    final sure = await confirm(
      context,
      words.addingRemoveAsk(found.title),
      [
        if (found.by case final by?) words.addingSharedBy(by),
        found.stays ? words.addingRemoveStays : words.addingRemoveAll,
      ].join(' '),
      words.commonRemove,
      destructive: true,
    );
    if (!sure || !context.mounted) return;
    final done = await administering(
      context,
      shared.door,
      words.addingRemoveReason,
      () => shared.remove(book),
    );
    gone = done.opened;
  });
  return gone;
}

Future<({bool opened, T? value})> administering<T>(
  BuildContext context,
  AdminDoor door,
  String reason,
  Future<T> Function() work,
) async {
  try {
    return (opened: true, value: await work());
  } on ApiFailure catch (failure) {
    if (failure.code != 'owner_required' || !context.mounted) rethrow;
  }
  final words = context.words;
  final result = await door.reopen(
    reason,
    () async =>
        context.mounted &&
        await adminPassword(
          context,
          (given) async =>
              doorProblem(words, await door.openWithPassword(given)),
          detail: reason,
        ),
  );
  if (result == DoorResult.opened) return (opened: true, value: await work());
  if (result != null && context.mounted) {
    toast(context, doorProblem(words, result)!);
  }
  return (opened: false, value: null);
}
