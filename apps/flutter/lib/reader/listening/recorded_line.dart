import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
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

class RecordedLine extends StatelessWidget {
  const RecordedLine(this.book, this.copy, {super.key});
  final CatalogBook book;
  final RecordedCopy copy;

  static List<String> facts(BuildContext context, RecordedCopy copy) => [
    if (copy.narrator case final reader?) context.words.listenReadBy(reader),
    if (copy.length case final length?)
      ?spellMinutes(context, heardMinutes(context, length)),
  ];

  @override
  Widget build(BuildContext context) {
    final color = Tones.of(context).coverCaption;
    final said = copy.playable
        ? facts(context, copy)
        : [unheardIn(context.words, copy.unheard)];
    return Padding(
      padding: const EdgeInsets.only(top: 4),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        spacing: 6,
        children: [
          WpGlyph(
            copy.playable ? Icons.headphones : Icons.info_outline,
            size: 17,
            color: color,
          ),
          Flexible(
            child: text(
              said.isEmpty ? context.words.libraryAudiobook : said.join(' · '),
              PhoneText.second.size,
              color: color,
              lines: copy.playable ? 2 : 8,
            ),
          ),
        ],
      ),
    );
  }
}
