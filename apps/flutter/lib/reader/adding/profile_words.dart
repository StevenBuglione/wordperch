import 'package:flutter/widgets.dart';

import '../../data/offline/kept_here.dart';
import '../../domain/arrival.dart';
import '../../domain/wire_values.dart' show ApiFailure;
import '../i18n/language.dart';
import '../library_session.dart';

Future<List<Arrival>?> _added(LibrarySession session) async {
  try {
    return (await session.adding?.door.list())?.items;
  } on ApiFailure catch (_) {
    return null;
  }
}

Future<Worded> deleteProfileWords(
  BuildContext context,
  LibrarySession session,
) async {
  final added = await _added(session);
  final kept = await KeptHere(
    session.api,
    session.reader.id,
    session.downloads,
  ).chosen;
  if (added != null && !added.any((item) => item.private)) {
    return (ReaderStrings words) => [
      words.settingsDeleteProfileBody,
      if (kept) words.signOutKeptHere,
    ].join(' ');
  }
  final shared =
      added == null ||
      added.any((item) => item.stage == ArrivalStage.added && item.everyone);
  return (ReaderStrings words) => [
    words.addingProfileBody,
    if (shared) words.addingProfileShared,
    if (kept) words.signOutKeptHere,
  ].join(' ');
}
