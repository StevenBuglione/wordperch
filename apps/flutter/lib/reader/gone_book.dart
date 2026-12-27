import 'package:material_ui/material_ui.dart';

import '../data/discovery.dart';
import '../kit.dart';
import 'book_overview.dart';
import 'i18n/language.dart';

class GoneBook extends StatelessWidget {
  const GoneBook(this.detail, this.notes, {this.centred = true, super.key});
  final Details detail;
  final VoidCallback notes;
  final bool centred;

  @override
  Widget build(BuildContext context) => Column(
    mainAxisSize: MainAxisSize.min,
    crossAxisAlignment: centred
        ? CrossAxisAlignment.center
        : CrossAxisAlignment.start,
    spacing: 16,
    children: [
      ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 420),
        child: text(
          context.words.libraryBookUnavailableWhy,
          16,
          height: 1.36,
          align: centred ? TextAlign.center : TextAlign.start,
          color: Tones.of(context).coverCaption,
          phone: PhoneText.body,
        ),
      ),
      if (detail.annotations > 0)
        action(
          context.words.libraryBookYourNotes,
          Icons.edit_note,
          notes,
          primary: true,
          prominent: true,
          size: 50,
        ),
    ],
  );
}
