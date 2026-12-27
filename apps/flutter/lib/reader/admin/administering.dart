import 'package:flutter/widgets.dart';

import '../../data/admin_door.dart';
import '../../data/api.dart';
import '../components.dart' show toast;
import '../devices/approval_prompt.dart';
import '../i18n/language.dart';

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
          detail: (_) => reason,
        ),
  );
  if (result == DoorResult.opened) return (opened: true, value: await work());
  if (result != null && context.mounted) {
    toast(
      context,
      result == DoorResult.notTrusted
          ? words.adminDoorApproveFirst
          : doorProblem(words, result)!,
    );
  }
  return (opened: false, value: null);
}
