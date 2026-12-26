import 'package:material_ui/material_ui.dart';

import '../../ui/adaptive.dart';
import '../../ui/couch/button.dart';
import '../i18n/language.dart';
import 'heard_book.dart';

Future<void> askElsewhere(BuildContext context, HeardBook book) async {
  final there = book.elsewhere;
  if (there == null) return;
  final played = book.playing, couch = displayOf(context).couch;
  if (played) book.pause();
  final go = await showDialog<bool>(
    context: context,
    builder: (context) {
      final words = context.words;
      Widget answer(String name, {required bool goes}) {
        void run() => Navigator.pop(context, goes);
        return couch
            ? CouchButton(name, null, run, first: goes)
            : TextButton(onPressed: run, autofocus: goes, child: Text(name));
      }

      final going = answer(words.readerChromeGoThere, goes: true);
      final staying = answer(words.tvPlaceStay, goes: false);
      return AlertDialog(
        title: Text(words.tvPlaceTwo),
        content: Text(switch (there.device) {
          final device? => words.listenElsewhereNamed(device),
          null => words.listenElsewhere,
        }),
        actions: couch ? [going, staying] : [staying, going],
      );
    },
  );
  if (!context.mounted) return;
  if (go ?? false) {
    await book.goThere();
  } else {
    book.stayHere();
  }
  if (played && context.mounted && !book.playing && book.error == null) {
    book.toggle();
  }
}
