import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../i18n/language.dart';

class DraftLine extends StatelessWidget {
  const DraftLine(this.words, {required this.discard, super.key});
  final String words;
  final VoidCallback? discard;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.only(top: 10),
    child: Row(
      children: [
        Expanded(
          child: text(words, 15, color: muted, phone: PhoneText.second),
        ),
        TextButton(
          onPressed: discard,
          child: Text(context.words.commonDiscard),
        ),
      ],
    ),
  );
}
