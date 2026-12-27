import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';

import '../../data/api/models.g.dart';
import '../../data/catalog.dart';
import '../../data/plays_here.dart';
import '../../data/recorded_copy.dart';
import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../front/reading_length.dart';
import '../i18n/language.dart';

String unheardIn(ReaderStrings words, String? format) => switch (format) {
  'opus' => words.libraryRecordingFormat('Opus'),
  'ogg' => words.libraryRecordingFormat('Ogg'),
  _ => words.libraryRecordingUnplayable,
};

String? unheardChaptersIn(BuildContext context, int many) {
  final words = context.words;
  return many == 0
      ? null
      : words.libraryChaptersUnheard(many, many, _here(context));
}

String _here(BuildContext context) {
  final words = context.words;
  if (kIsWeb) return words.libraryHereBrowser;
  if (defaultTargetPlatform != TargetPlatform.iOS) {
    return words.libraryHereDevice;
  }
  final screen = View.of(context).display;
  return screen.size.shortestSide / screen.devicePixelRatio < 600
      ? words.libraryHereIphone
      : words.libraryHereIpad;
}

class RecordedLine extends StatelessWidget {
  const RecordedLine(this.book, this.copy, {this.details, super.key});
  final CatalogBook book;
  final RecordedCopy copy;
  final AudiobookDetails? details;

  static List<String> facts(BuildContext context, RecordedCopy copy) => [
    if (copy.narrator case final reader?) context.words.listenReadBy(reader),
    if (copy.length case final length?)
      ?spellMinutes(context, heardMinutes(context, length)),
  ];

  @override
  Widget build(BuildContext context) {
    if (!copy.playable) {
      return _line(
        context,
        Icons.info_outline,
        unheardIn(context.words, copy.unheard),
        8,
      );
    }
    final said = facts(context, copy);
    final heard = _line(
      context,
      Icons.headphones,
      said.isEmpty ? context.words.libraryAudiobook : said.join(' · '),
      2,
    );
    return switch (unheardChaptersIn(
      context,
      details == null ? 0 : chaptersUnheard(details!),
    )) {
      null => heard,
      final silent => Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [heard, _line(context, Icons.info_outline, silent, 4)],
      ),
    };
  }

  Widget _line(BuildContext context, IconData icon, String said, int lines) {
    final color = Tones.of(context).coverCaption;
    return Padding(
      padding: const EdgeInsets.only(top: 4),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        spacing: 6,
        children: [
          WpGlyph(icon, size: 17, color: color),
          Flexible(
            child: text(
              said,
              PhoneText.second.size,
              color: color,
              lines: lines,
            ),
          ),
        ],
      ),
    );
  }
}
