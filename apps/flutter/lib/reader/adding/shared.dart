import 'package:flutter/widgets.dart';

import '../../data/adding/shared.dart';
import '../admin/administering.dart';
import '../admin/common.dart' show confirm;
import '../components.dart' show toast;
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
      (words) => words.addingRemoveAsk(found.title),
      (words) => [
        if (found.by case final by?) words.addingSharedBy(by),
        found.stays ? words.addingRemoveStays : words.addingRemoveAll,
      ].join(' '),
      (words) => words.commonRemove,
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
