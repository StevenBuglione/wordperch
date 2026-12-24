import 'package:flutter/widgets.dart';

import 'components.dart';
import 'i18n/language.dart';
import 'reading_session.dart';

Future<void> keepPlace(BuildContext context, ReadingSession r) async {
  final bool kept;
  try {
    kept = await r.save();
  } on Object catch (_) {
    return;
  }
  if (kept || !context.mounted) return;
  toast(context, context.words.clientYourPlaceChangedOnAnotherDevice);
}
